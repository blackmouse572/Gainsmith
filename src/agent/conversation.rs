//! The conversation agent (ADR 0004): for Members who turn on `converses`, small talk and questions get one coach
//! with tools. It reads the Member's logs, searches the web, and logs the Meals and Weigh-ins the Member says they
//! had, through the same recording code as the rest of the pipeline.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rig_agent::tool::{DynamicTool, IntoToolOutput, ToolExecutionError};
use rig_core::message::ToolName;
use serde::Deserialize;
use serde_json::{Value, json};

use super::answer::{self, RESEARCH, Search};
use super::{COACH, Failure, PARTNER, Reply, data, for_member, history, meal, standing, weigh_in};
use crate::ai::{self, AgentError, AgentLoop, AiClient, Source, Tool, ToolCall};
use crate::day;
use crate::models::{AiConnection, AiUsage, Card, Memory, Message, Purpose, User, kilograms};

/// Model calls in one reply: enough to look something up, log it and answer.
const MOST_TURNS: usize = 5;

const LOGS: &str = "You can log for the Member with your tools. When they say they ate or drank something, call \
log_meal with everything they had; when they say what they weighed, call log_weigh_in. Log only what they say they \
actually had: never a food they're only thinking about, asking about or were suggested, and never something the \
Thread shows is already logged. When they say they ate but not what or how much, ask them instead of guessing. After \
logging, confirm it in a few words; the Cards under your reply show the numbers. You can't fix or undo an Entry or \
change the Daily Target or the Training Plan; the Member does that by saying it in a message of its own.";

const LOST: &str = "Sorry, I lost my train of thought there. Say that again?";

pub async fn reply(
    ai: Arc<dyn AiClient>,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    replying_to: i64,
) -> Result<Reply, Failure> {
    let search = Search::of(connection);
    let system = format!(
        "{COACH} {PARTNER}\n\n{LOGS}\n\n{}\n\n{}",
        answer::looking_up(&search),
        standing(member).await?
    );
    let mut messages = history(subject).await?;
    messages.push(ai::Message::user(&subject.text));
    let main_model = connection.main_model.clone().unwrap_or_default();
    let web_search = matches!(search, Search::Built);
    let researches = matches!(search, Search::Research(_));
    let talk = Arc::new(Talk {
        ai: Arc::clone(&ai),
        member: member.clone(),
        subject: subject.clone(),
        replying_to,
        search,
        turn: Mutex::default(),
    });

    let (member_id, provider, model) = (member.id, connection.provider, main_model.clone());
    let record = move |usage| {
        let model = model.clone();
        async move { AiUsage::record(member_id, Some(replying_to), provider, &model, Purpose::Message, usage).await }
    };

    let mut agent = AgentLoop::new(ai, connection.credentials(), &main_model)
        .system(&for_member(system, member, &Memory::of(member.id).await?))
        .on_usage(record)
        .dynamic_tool(tool(meal::log_meal_tool(), &talk, log_meal)?)
        .dynamic_tool(tool(log_weigh_in_tool(), &talk, log_weigh_in)?);
    for spec in data::tools() {
        agent = agent.dynamic_tool(tool(spec, &talk, look_up)?);
    }
    if web_search {
        agent = agent.web_search();
    }
    if researches {
        agent = agent.dynamic_tool(tool(answer::research_tool(), &talk, research)?);
    }

    let ran = agent.run(&messages, MOST_TURNS).await;
    let turn = std::mem::take(&mut *talk.turn());
    let logged_text = turn
        .logged
        .iter()
        .map(|logged| logged.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let cards: Vec<Card> = turn.logged.into_iter().flat_map(|logged| logged.cards).collect();

    // Once something is logged the reply keeps its Cards, even when the run fails after it: retrying the message
    // would log it twice.
    let text = match (turn.failure, ran.reply) {
        (Some(Failure::App(error)), _) | (None, Err(AgentError::App(error))) => {
            if cards.is_empty() {
                return Err(Failure::App(error));
            }
            tracing::error!(%error, "a conversation reply failed after logging; keeping what it logged");
            String::new()
        }
        (Some(Failure::Ai(error)), _) | (None, Err(AgentError::Ai(error))) if cards.is_empty() => {
            return Err(Failure::Ai(error));
        }
        (_, Ok(text)) => text,
        _ if cards.is_empty() => return Ok(Reply::failed(LOST)),
        _ => String::new(),
    };
    let text = match text.trim() {
        "" if cards.is_empty() => LOST,
        "" => &logged_text,
        text => text,
    };
    let mut sources = ran.sources;
    sources.extend(turn.sources);
    let reply = answer::finish(member.id, replying_to, text, &sources).await?;

    Ok(cards.into_iter().fold(reply, Reply::card))
}

/// What every tool of one reply shares: who and what it answers, and what the tools did.
struct Talk {
    ai: Arc<dyn AiClient>,
    member: User,
    subject: Message,
    replying_to: i64,
    search: Search,
    turn: Mutex<Turn>,
}

#[derive(Default)]
struct Turn {
    logged: Vec<Reply>,
    sources: Vec<Source>,
    /// A tool's own failure, which the model only hears about as a failed call.
    failure: Option<Failure>,
}

impl Talk {
    fn turn(&self) -> MutexGuard<'_, Turn> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps what a logging tool recorded for the reply, and tells the model what it came to.
    fn keep(&self, logged: Reply) -> Value {
        if logged.cards.is_empty() {
            return json!({ "error": logged.text });
        }
        let mut summary = json!({ "logged": logged.text });
        for card in &logged.cards {
            match card {
                Card::Meal(meal) => {
                    let protein: f64 = meal.items.iter().map(|item| item.protein_g).sum();
                    summary["kcal"] = json!(meal.items.iter().map(|item| item.calories).sum::<i64>());
                    summary["protein_g"] = json!((protein * 10.0).round() / 10.0);
                }
                Card::Today(today) => summary["today"] = json!({ "kcal": today.kcal, "protein_g": today.protein }),
                _ => {}
            }
        }
        self.turn().logged.push(logged);

        summary
    }
}

/// A tool for the agent from its schema and what a call runs. A failure stops at the tool, so it is kept to fail
/// the reply once the run is over.
fn tool<Fut>(
    spec: Tool,
    talk: &Arc<Talk>,
    run: impl Fn(Arc<Talk>, ToolCall) -> Fut + Send + Sync + 'static,
) -> laravel::Result<DynamicTool>
where
    Fut: Future<Output = Result<Value, Failure>> + Send + 'static,
{
    let talk = Arc::clone(talk);
    let name = spec.name.clone();

    Ok(DynamicTool::new(
        ToolName::new(spec.name)?,
        spec.description,
        spec.parameters,
        move |arguments| {
            let call = ToolCall {
                id: String::new(),
                name: name.clone(),
                arguments,
            };
            let talk = Arc::clone(&talk);
            let running = run(Arc::clone(&talk), call);
            Box::pin(async move {
                match running.await {
                    Ok(result) => result.into_tool_output(),
                    Err(failure) => {
                        talk.turn().failure.get_or_insert(failure);
                        Err(ToolExecutionError::other("The tool failed."))
                    }
                }
            })
        },
    ))
}

async fn look_up(talk: Arc<Talk>, call: ToolCall) -> Result<Value, Failure> {
    Ok(data::look_up(&talk.member, &call).await?)
}

async fn research(talk: Arc<Talk>, call: ToolCall) -> Result<Value, Failure> {
    let Search::Research(credentials) = &talk.search else {
        return Ok(json!({ "error": format!("There is no tool called `{RESEARCH}`.") }));
    };
    let (result, found) = answer::research(&*talk.ai, credentials, talk.member.id, talk.replying_to, &call).await?;
    talk.turn().sources.extend(found);

    Ok(result)
}

async fn log_meal(talk: Arc<Talk>, call: ToolCall) -> Result<Value, Failure> {
    let draft = match serde_json::from_value::<meal::Draft>(call.arguments) {
        Ok(draft) if !draft.items.is_empty() => draft,
        _ => return Ok(json!({ "error": "Give log_meal every item the Member ate." })),
    };
    let logged = meal::record(&talk.member, &talk.subject, draft).await?;

    Ok(talk.keep(logged))
}

const LOG_WEIGH_IN: &str = "log_weigh_in";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Kg,
    Lb,
}

/// What the model hands to `log_weigh_in`: the weight and its unit, which the code turns into kilograms.
#[derive(Deserialize)]
struct Weighed {
    weight: Value,
    unit: Unit,
    #[serde(default)]
    days_ago: i64,
    #[serde(default)]
    time: Option<String>,
}

async fn log_weigh_in(talk: Arc<Talk>, call: ToolCall) -> Result<Value, Failure> {
    let Ok(weighed) = serde_json::from_value::<Weighed>(call.arguments) else {
        return Ok(json!({ "error": "Give log_weigh_in the weight the Member said and its unit." }));
    };
    let value = match &weighed.weight {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().replace(',', ".").parse().ok(),
        _ => None,
    };
    // Without a unit a number is ambiguous (the model may have converted it already), so serde refuses it above.
    let weight_kg = value.map(|value| match weighed.unit {
        Unit::Kg => value,
        Unit::Lb => kilograms(value),
    });
    let Some(weight_kg) = weight_kg.filter(|kg| weigh_in::is_body_weight(*kg)) else {
        return Ok(json!({ "error": format!("`{}` isn't a body weight, so nothing was logged.", weighed.weight) }));
    };
    let weight_kg = weigh_in::round2(weight_kg);
    let when = day::When::days_back(weighed.days_ago)
        .at_clock(weighed.time.as_deref().and_then(day::clock_in))
        .picked(talk.subject.logged_at);
    let logged = weigh_in::record(&talk.member, talk.subject.id, weight_kg, when).await?;

    Ok(talk.keep(logged))
}

fn log_weigh_in_tool() -> Tool {
    Tool {
        name: LOG_WEIGH_IN.into(),
        description: "Log a Weigh-in the Member says they made.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "weight": {
                    "type": "number",
                    "description": "The number in the unit below. Don't convert it to kilograms, the app does that. \
                                    For stones, give the whole weight in pounds (14 lb to the stone): \"9 st 11\" \
                                    is 137."
                },
                "unit": {
                    "type": "string",
                    "enum": ["kg", "lb"],
                    "description": "The unit of `weight`: kg, or lb for pounds and stones."
                },
                "days_ago": {
                    "type": "integer",
                    "description": "0 when weighed today, 1 for yesterday, and so on."
                },
                "time": {
                    "type": "string",
                    "description": "The time of day the Member weighed, as HH:MM in 24 hours, only when they say it."
                }
            },
            "required": ["weight", "unit"]
        }),
    }
}

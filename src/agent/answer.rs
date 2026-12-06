//! Answers a Member's question: about their own history from real Entries, through the read-only data tools, and
//! advice or research from what the model knows and, when the Member's key allows it, a web search.

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Failure, Reply, data, for_member, live, record_usage};
use crate::ai::{self, AiClient, Credentials, Generation, Provider, Source, Tool, ToolCall};
use crate::day;
use crate::models::{AiConnection, AiUsage, Memory, Message, Purpose, User};

/// Rounds of tool calls before the model must answer with what it has.
const MOST_LOOK_UPS: usize = 4;

/// The model a DeepSeek Member's web searches run on, through their OpenRouter key: DeepSeek's own, so the
/// research reads the same as the rest of the reply.
const RESEARCHER: &str = "deepseek/deepseek-v3.2";

pub(super) const RESEARCH: &str = "research";

pub async fn question(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    replying_to: i64,
) -> Result<Reply, Failure> {
    let mut messages = super::history(subject).await?;
    messages.push(ai::Message::user(&subject.text));
    let credentials = connection.credentials();
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let search = Search::of(connection);
    let mut tools = data::tools();
    if let Search::Research(_) = search {
        tools.push(research_tool());
    }
    let mut generation = Generation {
        system: for_member(instructions(member, &search)?, member, &Memory::of(member.id).await?),
        messages,
        tools,
        web_search: matches!(search, Search::Built),
    };
    let mut sources = Vec::new();

    for _ in 0..MOST_LOOK_UPS {
        let generated = ai.generate(&credentials, main_model, &generation).await?;
        record_usage(connection, member.id, replying_to, main_model, generated.usage).await?;
        sources.extend(generated.sources);
        if generated.tool_calls.is_empty() {
            return finish(member.id, replying_to, &generated.text, &sources).await;
        }

        generation
            .messages
            .push(ai::Message::calling(&generated.text, generated.tool_calls.clone()));
        for call in &generated.tool_calls {
            let result = match &search {
                Search::Research(key) if call.name == RESEARCH => {
                    let (result, found) = research(ai, key, member.id, replying_to, call).await?;
                    sources.extend(found);
                    result
                }
                _ => data::look_up(member, call).await?,
            };
            generation.messages.push(ai::Message::tool_result(call, &result));
        }
    }

    generation.tools.clear();
    generation.web_search = false;
    let generated = ai.generate(&credentials, main_model, &generation).await?;
    record_usage(connection, member.id, replying_to, main_model, generated.usage).await?;
    sources.extend(generated.sources);
    finish(member.id, replying_to, &generated.text, &sources).await
}

/// How the model can reach the web, if at all.
pub(super) enum Search {
    /// OpenRouter searches while the main model writes.
    Built,
    /// A DeepSeek Member's extra OpenRouter key runs a search as a tool call.
    Research(Credentials),
    None,
}

impl Search {
    pub(super) fn of(connection: &AiConnection) -> Self {
        match connection.provider {
            Provider::OpenRouter => Search::Built,
            Provider::DeepSeek if connection.has_jev_key() => Search::Research(connection.decision_credentials()),
            Provider::DeepSeek => Search::None,
        }
    }
}

#[derive(Deserialize)]
struct Query {
    query: String,
}

/// Searches the web on OpenRouter for a DeepSeek Member and hands the findings back to the main model.
pub(super) async fn research(
    ai: &dyn AiClient,
    credentials: &Credentials,
    member_id: i64,
    replying_to: i64,
    call: &ToolCall,
) -> Result<(Value, Vec<Source>), Failure> {
    let Ok(Query { query }) = serde_json::from_value(call.arguments.clone()) else {
        return Ok((json!({ "error": "Give a query to search for." }), Vec::new()));
    };
    let generation = Generation {
        system: "Search the web and report what reliable sources say, briefly, with the numbers they give. \
                 Prefer research, health bodies and sports-science sources over blogs and shops."
            .into(),
        messages: vec![ai::Message::user(&query)],
        web_search: true,
        ..Generation::default()
    };
    let found = ai.generate(credentials, RESEARCHER, &generation).await?;
    AiUsage::record(
        member_id,
        Some(replying_to),
        Provider::OpenRouter,
        RESEARCHER,
        Purpose::Message,
        found.usage,
    )
    .await?;

    Ok((
        json!({ "findings": found.text, "sources": found.sources }),
        found.sources,
    ))
}

pub(super) fn research_tool() -> Tool {
    Tool {
        name: RESEARCH.into(),
        description: "Search the web for current facts, studies or guidance, such as the protein research on \
                      muscle gain or what is in a product. Returns findings with their sources."
            .into(),
        parameters: json!({
            "type": "object",
            "properties": { "query": { "type": "string", "description": "What to look up, in English." } },
            "required": ["query"]
        }),
    }
}

/// Sends the answer, with the pages it drew on listed under it when the model didn't link them itself.
pub(super) async fn finish(member_id: i64, replying_to: i64, text: &str, sources: &[Source]) -> Result<Reply, Failure> {
    let text = match text.trim() {
        "" => "I couldn't work that out from your logs. Try asking another way.".to_owned(),
        text => with_sources(text, sources),
    };
    live::delta(member_id, replying_to, &text).await?;

    Ok(Reply::new(text))
}

/// Most cited pages listed under an answer.
const MOST_SOURCES: usize = 5;

fn with_sources(text: &str, sources: &[Source]) -> String {
    let mut listed: Vec<&Source> = Vec::new();
    for source in sources {
        if !text.contains(&source.url) && !listed.iter().any(|seen| seen.url == source.url) {
            listed.push(source);
        }
    }
    if listed.is_empty() {
        return text.to_owned();
    }

    let mut text = format!("{text}\n\n**Sources**");
    for source in listed.into_iter().take(MOST_SOURCES) {
        let title = source.title.replace(['[', ']'], "");
        text.push_str(&format!("\n- [{title}]({})", source.url));
    }

    text
}

fn instructions(member: &User, search: &Search) -> laravel::Result<String> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;

    Ok(format!(
        "You are Gainsmith, a friendly coach in a gym tracker that helps a skinny Member gain weight. \
Today is {weekday} {today}; a Day runs from 4 AM to 4 AM. {}",
        looking_up(search),
        weekday = today.strftime("%A"),
    ))
}

/// How to answer from the Member's logs and the web: never a made-up number about them.
pub(super) fn looking_up(search: &Search) -> String {
    let web = match search {
        Search::Built => {
            "You can search the web. Search when the answer depends on current facts, research or products, \
and name the sources you used as Markdown links."
        }
        Search::Research(_) => {
            "Call research to search the web when the answer depends on current facts, research or products, \
and name the sources you used as Markdown links."
        }
        Search::None => {
            "You can't search the web with this AI key, so answer from what you know, and say so when the \
Member asks for something current."
        }
    };

    format!(
        "When the Member asks about their own history, use the data tools to look up every number you give about them, \
and never estimate, guess or invent one. When a tool finds nothing, say plainly that there isn't enough logged to \
answer, and what to log. Weigh-ins, Meals and Food Items, Workouts with their sets, and the Training Plan can all be \
looked up. Turn words like \"yesterday\" or \"last week\" into Days counted back from today. \
When the Member asks for advice or to look something up, give practical, evidence-based advice for gaining weight \
and muscle, and check their logs first when that makes it more useful. {web} \
Give weights to one decimal and calories and protein as whole \
numbers. Keep a simple question to one to three short sentences. For advice or research, use Markdown: a short \
answer first, then bullet points, **bold** for the key numbers, and a small table only when comparing options. \
Never write more than about 200 words."
    )
}

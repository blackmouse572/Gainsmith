//! Suggestions: a few concrete foods that close the Day's gap, shaped by the Member's Memories and the time of Day.
//! Each one logs as a Meal with one tap.

use serde::Deserialize;
use serde_json::json;

use super::{Failure, Reply, for_member, meal};
use crate::ai::{self, AiClient, Generation, Tool};
use crate::day;
use crate::models::{
    AiConnection, AiUsage, Author, Card, Memory, Message, Purpose, Slot, SuggestedFood, SuggestionCard, User,
};
use crate::today::{Pace, Today, round_to_ten, thousands};

const SUGGEST_FOODS: &str = "suggest_foods";

/// How many foods a Suggestion Card offers at most.
const MOST_FOODS: usize = 3;

/// How far back a Suggestion still frames the Member's next message, like "đồ quốc tế đi".
const FOLLOW_UP_SECONDS: i64 = 3 * 60 * 60;

/// How many messages back to look for it: the Member may have been asked a question in between.
const FOLLOW_UP_MESSAGES: u64 = 4;

/// The Suggestion Card the coach offered just before this message, which the message may be answering.
pub(super) async fn just_offered(message: &Message) -> laravel::Result<Option<SuggestionCard>> {
    let earlier = Message::query()
        .filter(Message::user_id.eq(message.user_id))
        .filter(Message::id.lt(message.id))
        .order_by(Message::id.desc())
        .limit(FOLLOW_UP_MESSAGES)
        .get()
        .await?;

    Ok(earlier
        .into_iter()
        .filter(|earlier| earlier.author == Author::Agent)
        .filter(|earlier| message.created_at.as_second() - earlier.created_at.as_second() <= FOLLOW_UP_SECONDS)
        .find_map(|earlier| {
            earlier.cards.iter().find_map(|card| match card {
                Card::Suggestion(card) => Some(card.clone()),
                _ => None,
            })
        }))
}

/// What the coach just offered, in words a model reads.
pub(super) fn offered(card: &SuggestionCard) -> String {
    let foods: Vec<&str> = card.foods.iter().map(|food| food.name.as_str()).collect();
    format!("(Suggested: {}.)", foods.join("; "))
}

pub async fn suggest(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    replying_to: i64,
) -> Result<Reply, Failure> {
    let now = laravel::now().timestamp();
    let today = Today::of(member).await?;
    if today.is_done() {
        return Ok(Reply::new(
            "You've reached your Daily Target for calories and protein, so there's no gap to close today.",
        )
        .card(meal::today_card(&today)));
    }

    let local = now.in_tz(&member.time_zone).map_err(laravel::Error::from)?;
    let slot = Slot::at(local.hour(), local.minute());
    let pace = today.pace_at(now, &member.time_zone)?;
    let memories = Memory::of(member.id).await?;
    let earlier = just_offered(subject).await?;
    let mut system = instructions(&today, slot, &day::clock(now, &member.time_zone)?);
    if let Some(earlier) = &earlier {
        system.push_str(&format!(
            " You just suggested {}. Offer different foods this time, unless the Member asks for one of those again.",
            earlier
                .foods
                .iter()
                .map(|food| food.name.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let request = match subject.text.trim() {
        "" => "What should I eat next?",
        text => text,
    };
    let mut messages = super::history(subject).await?;
    messages.push(ai::Message::user(request));
    let generation = Generation {
        system: for_member(system, member, &memories),
        messages,
        tools: vec![suggest_foods_tool()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    AiUsage::record(
        member.id,
        Some(replying_to),
        connection.provider,
        main_model,
        Purpose::Message,
        generated.usage,
    )
    .await?;

    let suggested = generated
        .tool_calls
        .iter()
        .find(|call| call.name == SUGGEST_FOODS)
        .and_then(|call| serde_json::from_value::<Suggested>(call.arguments.clone()).ok());
    let avoided = avoided_foods(&memories);
    let foods: Vec<SuggestedFood> = suggested
        .as_ref()
        .map(|suggested| suggested.foods.iter())
        .into_iter()
        .flatten()
        .filter(|food| !food.name.trim().is_empty())
        .filter(|food| !avoided.iter().any(|avoided| mentions(&food.name, avoided)))
        .take(MOST_FOODS)
        .map(SuggestedFood::from)
        .collect();
    let Some(suggested) = suggested.filter(|_| !foods.is_empty()) else {
        let text = generated.text.trim();
        return Ok(Reply::new(if text.is_empty() {
            "I couldn't come up with ideas just now. Ask me again in a moment."
        } else {
            text
        }));
    };

    let text = match suggested.reply.trim() {
        "" => lead_in(foods.len(), &today),
        reply => reply.to_owned(),
    };

    Ok(Reply::new(text).card(Card::Suggestion(SuggestionCard {
        slot,
        time: day::clock(now, &member.time_zone)?,
        title: title(&today, pace),
        why: suggested.why.trim().to_owned(),
        foods,
    })))
}

#[derive(Debug, Deserialize)]
struct Suggested {
    #[serde(default)]
    reply: String,
    #[serde(default)]
    why: String,
    foods: Vec<meal::DraftItem>,
}

impl From<&meal::DraftItem> for SuggestedFood {
    fn from(food: &meal::DraftItem) -> Self {
        Self {
            name: food.name.trim().to_owned(),
            amount: food.amount.trim().to_owned(),
            calories: food.calories.max(0.0).round() as i64,
            protein_g: (food.protein_g.max(0.0) * 10.0).round() / 10.0,
            activity_id: None,
            logged: false,
        }
    }
}

fn instructions(today: &Today, slot: Slot, clock: &str) -> String {
    let gap = match (today.kcal.left(), today.protein.left()) {
        (0, protein) => format!("Calories are done for today, but {protein} g protein is still missing"),
        (kcal, 0) => format!("{} kcal is still missing today, and protein is done", thousands(kcal)),
        (kcal, protein) => format!(
            "{} kcal and {protein} g protein are still missing today",
            thousands(kcal)
        ),
    };
    let slot = match slot {
        Slot::Breakfast => "breakfast",
        Slot::Lunch => "lunch",
        Slot::Dinner => "dinner",
        Slot::Snack => "a snack",
    };

    format!(
        "You are Gainsmith, a coach in a gym tracker that helps a skinny Member gain weight. It is {clock}, time for \
{slot}. {gap}. Call {SUGGEST_FOODS} once with {MOST_FOODS} different foods the Member could have now, each one a \
single realistic serving that on its own closes a good part of that gap without going far past it. Give each food's \
amount, calories and grams of protein, and lean on protein when protein is behind.

The Member's message comes first. When it asks for a cuisine, style, dish, place or mood (\"international food\", \
\"đồ Nhật\", \"something sweet\", \"no rice\", \"from 7-Eleven\"), every pick must be exactly that, even when it is \
nothing like their usual foods or Memories. Only when it asks for nothing in particular, lean on their Memories and on \
cheap foods that are easy to get in Vietnam, and mix it up instead of reaching for the same dishes every time. Never \
suggest a food their Memories rule out.

In `reply`, talk to the Member in one or two short sentences, the way a gym buddy would hand over these picks: react \
to what they asked for, and say it fresh each time instead of a set phrase. Don't list the foods there, the Card \
shows them. In `why`, say in one short sentence what shaped the picks: their request, a Memory, budget or the time of \
day. Keep dish names the way people say them, so Vietnamese dishes keep their Vietnamese names."
    )
}

/// "1,360 kcal to go" when on pace, or how far behind pace the Member is.
fn title(today: &Today, pace: Pace) -> String {
    if pace.kcal_behind >= 100 && pace.is_behind() {
        return format!("{} kcal behind pace", thousands(round_to_ten(pace.kcal_behind)));
    }

    match (today.kcal.left(), today.protein.left()) {
        (0, protein) => format!("Close the gap: {protein} g protein"),
        (kcal, 0) => format!("Close the gap: {} kcal", thousands(kcal)),
        (kcal, protein) => format!("Close the gap: {protein} g protein, {} kcal", thousands(kcal)),
    }
}

fn lead_in(count: usize, today: &Today) -> String {
    let (ideas, fit) = match count {
        1 => ("One idea", "fits"),
        2 => ("Two ideas", "fit"),
        _ => ("Three ideas", "fit"),
    };
    match today.kcal.left() {
        0 => format!("{ideas} for the {} g protein you still need:", today.protein.left()),
        kcal => format!("{ideas} that {fit} the {} kcal you have left:", thousands(kcal)),
    }
}

/// The foods the Member ruled out in Onboarding ("Avoids beef"); the model also reads every Memory.
fn avoided_foods(memories: &[Memory]) -> Vec<String> {
    memories
        .iter()
        .filter_map(|memory| memory.text.strip_prefix("Avoids "))
        .map(|food| food.trim().to_lowercase())
        .filter(|food| !food.is_empty())
        .collect()
}

fn mentions(name: &str, food: &str) -> bool {
    name.to_lowercase().contains(food)
}

fn suggest_foods_tool() -> Tool {
    Tool {
        name: SUGGEST_FOODS.into(),
        description: "Offers the Member foods to eat next, each loggable as a Meal with one tap.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "reply": {
                    "type": "string",
                    "description": "What you say to the Member with the picks, in one or two short, lively sentences."
                },
                "why": {
                    "type": "string",
                    "description": "One short sentence on what shaped the picks, like \"No beef, from your Memories.\""
                },
                "foods": {
                    "type": "array",
                    "maxItems": MOST_FOODS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "Like \"Greek yogurt + granola\"." },
                            "amount": { "type": "string", "description": "Like \"200 g + 40 g\" or \"1 bowl\"." },
                            "calories": { "type": "number", "description": "Kilocalories for that amount." },
                            "protein_g": { "type": "number", "description": "Grams of protein for that amount." }
                        },
                        "required": ["name", "amount", "calories", "protein_g"]
                    }
                }
            },
            "required": ["reply", "why", "foods"]
        }),
    }
}

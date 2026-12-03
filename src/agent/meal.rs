use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use serde::Deserialize;
use serde_json::json;

use super::{Failure, Reply};
use crate::ai::{self, AiClient, Generation, Tool};
use crate::day;
use crate::models::{
    Activity, AiConnection, Card, FoodItem, FoodItemView, Meal, MealCard, Slot, Subject, TodayCard, User,
};
use crate::today::{Today, thousands};

const LOG_MEAL: &str = "log_meal";

const NUTRITIONIST: &str = "You log meals for a gym tracker. The Member writes what they ate in Vietnamese, English \
or a mix. Call log_meal once with every food or drink as its own item, keeping the Member's own names (\"cơm tấm sườn\", \
\"trứng ốp la\"). Estimate a realistic amount for one serving when they don't say, and its calories and grams of \
protein for that amount, using typical Vietnamese portions for Vietnamese dishes. Only if you can't tell what they \
ate, reply with one short question instead of calling the tool.";

/// The main model reads the Meal into Food Items; the Meal is saved at once, with a Meal Card and a Today Card.
pub async fn log(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    message_id: i64,
    text: &str,
) -> Result<Reply, Failure> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    let generation = Generation {
        system: format!(
            "{NUTRITIONIST} Today is {}. When the Member says they ate it on an earlier day, like \"yesterday\", \
             set days_ago.",
            today.strftime("%A %-d %B %Y")
        ),
        messages: vec![ai::Message::user(text)],
        tools: vec![log_meal_tool()],
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;

    let draft = generated
        .tool_calls
        .iter()
        .find(|call| call.name == LOG_MEAL)
        .and_then(|call| serde_json::from_value::<Draft>(call.arguments.clone()).ok())
        .filter(|draft| !draft.items.is_empty());
    let Some(draft) = draft else {
        let question = generated.text.trim();
        return Ok(Reply::new(if question.is_empty() {
            "What did you eat? Name the dishes and I'll log them."
        } else {
            question
        }));
    };

    Ok(record(member, message_id, draft).await?)
}

/// What the main model hands to `log_meal`.
#[derive(Debug, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub slot: Option<String>,
    /// How many Days back the Member ate it: 0 for today, 1 for yesterday.
    #[serde(default)]
    pub days_ago: i64,
    pub items: Vec<DraftItem>,
}

#[derive(Debug, Deserialize)]
pub struct DraftItem {
    pub name: String,
    #[serde(default)]
    pub amount: String,
    pub calories: f64,
    pub protein_g: f64,
}

async fn record(member: &User, message_id: i64, draft: Draft) -> laravel::Result<Reply> {
    let days_back = draft.days_ago.max(0);
    if days_back > day::MOST_DAYS_BACK {
        return Ok(Reply::new(day::TOO_FAR_BACK));
    }
    let now = laravel::now().timestamp();
    let today = day::of(now, &member.time_zone)?;
    let mut eaten_at = now.minus(days_back.days());
    let local = eaten_at.in_tz(&member.time_zone)?;
    let named = draft.slot.as_deref().and_then(Slot::from_key);
    let slot = named.unwrap_or_else(|| Slot::at(local.hour(), local.minute()));
    let day = day::of(eaten_at, &member.time_zone)?;
    if let (true, Some(slot)) = (days_back > 0, named) {
        eaten_at = usual_time(slot, day, &member.time_zone)?;
    }

    let (meal, items, activity) = db::transaction(async |_tx| {
        let meal = create!(Meal {
            user_id: member.id,
            message_id: Some(message_id),
            slot,
            eaten_at,
            day,
        })
        .await?;
        let mut items = Vec::with_capacity(draft.items.len());
        for item in &draft.items {
            items.push(
                create!(FoodItem {
                    meal_id: meal.id,
                    name: item.name.trim(),
                    amount: item.amount.trim(),
                    calories: item.calories.max(0.0).round() as i64,
                    protein_g: (item.protein_g.max(0.0) * 10.0).round() / 10.0,
                })
                .await?,
            );
        }
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(message_id),
            subject_type: Subject::Meal,
            subject_id: meal.id,
            summary: summary(slot, &items),
        })
        .await?;

        Ok((meal, items, activity))
    })
    .await?;

    let today_date = today;
    let today = Today::on(member, day).await?;
    let calories: i64 = items.iter().map(|item| item.calories).sum();
    let text = if days_back == 0 {
        format!(
            "Logged {} kcal. {} so far today, {}",
            thousands(calories),
            thousands(today.kcal.eaten),
            lowercase_first(&today.summary())
        )
    } else {
        format!(
            "Logged {} kcal for {}. That Day comes to {} kcal and {} g protein.",
            thousands(calories),
            day::label(day, today_date),
            thousands(today.kcal.eaten),
            today.protein.eaten
        )
    };

    Ok(Reply::new(text)
        .card(Card::Meal(MealCard {
            activity_id: activity.id,
            meal_id: meal.id,
            slot,
            time: day::clock(eaten_at, &member.time_zone)?,
            items: items.iter().map(FoodItemView::from).collect(),
            undone: false,
        }))
        .card(today_card(&today)))
}

/// When a backdated Meal of this slot was most likely eaten, on its Day.
fn usual_time(slot: Slot, day: civil::Date, time_zone: &str) -> laravel::Result<Timestamp> {
    let (hour, minute) = match slot {
        Slot::Breakfast => (8, 0),
        Slot::Lunch => (12, 30),
        Slot::Snack => (15, 30),
        Slot::Dinner => (19, 0),
    };

    Ok(day.at(hour, minute, 0, 0).in_tz(time_zone)?.timestamp())
}

/// The Today Card for where the Member stands now.
pub fn today_card(today: &Today) -> Card {
    Card::Today(TodayCard {
        day: today.day,
        kcal: Some(today.kcal),
        protein: Some(today.protein),
    })
}

fn summary(slot: Slot, items: &[FoodItem]) -> String {
    let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
    let slot = match slot {
        Slot::Breakfast => "Breakfast",
        Slot::Lunch => "Lunch",
        Slot::Dinner => "Dinner",
        Slot::Snack => "Snack",
    };

    format!("{slot}: {}", names.join(", "))
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn log_meal_tool() -> Tool {
    Tool {
        name: LOG_MEAL.into(),
        description: "Log what the Member ate as one Meal of Food Items.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "days_ago": {
                    "type": "integer",
                    "description": "0 when eaten today, 1 for yesterday, and so on."
                },
                "slot": {
                    "type": "string",
                    "enum": ["breakfast", "lunch", "dinner", "snack"],
                    "description": "Only when the Member names the meal or it is obvious."
                },
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "The food as the Member called it." },
                            "amount": { "type": "string", "description": "Like \"1 plate\", \"2 eggs\", \"1 glass · 250 ml\"." },
                            "calories": { "type": "number", "description": "Kilocalories for that amount." },
                            "protein_g": { "type": "number", "description": "Grams of protein for that amount." }
                        },
                        "required": ["name", "amount", "calories", "protein_g"]
                    }
                }
            },
            "required": ["items"]
        }),
    }
}

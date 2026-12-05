//! Changing the Daily Target in plain words ("set my target to 2,800 kcal and 160 g protein", "my PT says 3,000").
//! The main model reads the numbers, the gate checks the change against what the Member asked, and the change is
//! saved like an edit in Settings: a new target and an Activity item the Member can undo.

use serde::Deserialize;
use serde_json::json;

use super::{Failure, Reply, correction, record_usage};
use crate::ai::{self, AiClient, Generation, Tool};
use crate::models::{AiConnection, DailyTarget, Message, TargetSource, User};
use crate::today::thousands;

const SET: &str = "set_daily_target";
const CALORIES: std::ops::RangeInclusive<i64> = 1200..=6000;
const PROTEIN_G: std::ops::RangeInclusive<i64> = 30..=400;

#[derive(Debug, Deserialize)]
struct Asked {
    calories: Option<i64>,
    protein_g: Option<i64>,
    /// "pt" when the Member says the numbers come from their PT, "own" when they are the Member's own.
    numbers_from: Option<String>,
}

pub async fn change(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
) -> Result<Reply, Failure> {
    let Some(current) = DailyTarget::current(member.id).await? else {
        return Ok(Reply::new(
            "You don't have a Daily Target yet. Finish Onboarding to set one.",
        ));
    };

    let generation = Generation {
        system: instructions(&current),
        messages: vec![ai::Message::user(&subject.text)],
        tools: vec![tool()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    record_usage(connection, member.id, subject.id, main_model, generated.usage).await?;

    let Some(asked) = generated
        .tool_calls
        .iter()
        .find(|call| call.name == SET)
        .and_then(|call| serde_json::from_value::<Asked>(call.arguments.clone()).ok())
    else {
        let question = generated.text.trim();
        return Ok(Reply::new(if question.is_empty() {
            "What should your Daily Target be? Tell me the calories and protein a day."
        } else {
            question
        }));
    };

    let calories = asked.calories.unwrap_or(current.calories);
    let protein_g = asked.protein_g.unwrap_or(current.protein_g);
    if !CALORIES.contains(&calories) || !PROTEIN_G.contains(&protein_g) {
        return Ok(Reply::new(
            "That doesn't look like a Daily Target I can use. Calories go from 1,200 to 6,000 a day and protein \
             from 30 to 400 g.",
        ));
    }
    let source = match asked.numbers_from.as_deref() {
        Some("pt") => TargetSource::Pt,
        Some("own") => TargetSource::Adjusted,
        _ if current.source == TargetSource::Pt => TargetSource::Pt,
        _ => TargetSource::Adjusted,
    };

    let description = format!(
        "change the Daily Target to {} kcal and {protein_g} g protein a day{}",
        thousands(calories),
        if source == TargetSource::Pt {
            ", as the PT's numbers"
        } else {
            ""
        }
    );
    if !correction::asked_for(ai, connection, subject, &description).await? {
        return Ok(Reply::new(format!(
            "I didn't {description}, because I'm not sure that's what you asked. Tell me the exact numbers, or \
             change it in Settings."
        )));
    }

    Ok(
        match DailyTarget::edit(member.id, Some(subject.id), calories, protein_g, source).await? {
            Some(activity) => Reply::new(format!(
                "Done: {}. It counts from today, and you can undo it from Activity.",
                activity.summary
            )),
            None => Reply::new(format!(
                "Your Daily Target is already {} kcal and {protein_g} g protein.",
                thousands(calories)
            )),
        },
    )
}

fn instructions(current: &DailyTarget) -> String {
    let source = match current.source {
        TargetSource::Calculated => "calculated in Onboarding",
        TargetSource::Adjusted => "set by the Member",
        TargetSource::Pt => "the PT's numbers",
    };

    format!(
        "You change the Daily Target in a gym tracker. The Member's Daily Target is {} kcal and {} g protein a \
         day ({source}). Call {SET} with only the numbers the Member gives; leave out what they don't change. Set \
         numbers_from to \"pt\" when they say the numbers come from their PT or coach, \"own\" when they say \
         they're their own, and leave it out otherwise. Never pick numbers yourself: if the Member doesn't give \
         a number, reply with one short question instead of calling the tool.",
        thousands(current.calories),
        current.protein_g
    )
}

fn tool() -> Tool {
    Tool {
        name: SET.into(),
        description: "Change the Member's Daily Target to the numbers they gave.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "calories": { "type": "integer", "description": "Kilocalories a day." },
                "protein_g": { "type": "integer", "description": "Grams of protein a day." },
                "numbers_from": { "type": "string", "enum": ["pt", "own"] }
            }
        }),
    }
}

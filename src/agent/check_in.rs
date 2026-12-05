//! Check-ins the Member asks for in plain words, and follow-ups the agent sets on its own. A one-time Check-in is
//! scheduled at once; a repeating one waits for the Member's Confirm.

use laravel::model::create;
use laravel::time::{Timestamp, civil};
use serde::Deserialize;
use serde_json::json;

use super::{Failure, Reply, record_usage};
use crate::ai::{self, AiClient, Generation, Tool};
use crate::check_ins;
use crate::models::{AiConnection, Card, CheckIn, CheckInKind, ConfirmCard, ConfirmState, Message, Repeats, User};

const SCHEDULE: &str = "schedule_check_in";
const LONGEST_TEXT: usize = 140;

#[derive(Debug, Deserialize)]
struct Asked {
    text: String,
    time: String,
    date: Option<String>,
    repeats: Repeats,
}

pub async fn schedule(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
) -> Result<Reply, Failure> {
    let now = laravel::now().timestamp();
    let generation = Generation {
        system: instructions(member, now)?,
        messages: vec![ai::Message::user(&subject.text)],
        tools: vec![tool()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    record_usage(connection, member.id, subject.id, main_model, generated.usage).await?;

    let asked = generated
        .tool_calls
        .iter()
        .find(|call| call.name == SCHEDULE)
        .and_then(|call| serde_json::from_value::<Asked>(call.arguments.clone()).ok());
    let plan = match asked {
        Some(asked) => Plan::from(asked, member, now)?,
        None => None,
    };
    let Some(plan) = plan else {
        let text = generated.text.trim();
        return Ok(Reply::new(if text.is_empty() {
            "When should I check in? Tell me a time, like 9:00 tomorrow."
        } else {
            text
        }));
    };

    Ok(plan.save(member, subject.id).await?)
}

/// A Check-in the model asked for, checked and placed in time.
struct Plan {
    text: String,
    time: civil::Time,
    repeats: Repeats,
    first: Timestamp,
}

impl Plan {
    fn from(asked: Asked, member: &User, now: Timestamp) -> laravel::Result<Option<Self>> {
        let text: String = asked.text.trim().chars().take(LONGEST_TEXT).collect();
        let Ok(time) = civil::Time::strptime("%H:%M", asked.time.trim()) else {
            return Ok(None);
        };
        if text.is_empty() {
            return Ok(None);
        }

        let on_date = asked
            .date
            .and_then(|date| date.parse::<civil::Date>().ok())
            .map(|date| date.to_datetime(time).in_tz(&member.time_zone))
            .transpose()?
            .map(|at| at.timestamp())
            .filter(|at| *at > now);
        let first = match on_date {
            Some(first) => first,
            None => check_ins::next_after(time, None, now, &member.time_zone)?,
        };

        Ok(Some(Self {
            text,
            time,
            repeats: asked.repeats,
            first,
        }))
    }

    async fn save(self, member: &User, message_id: i64) -> laravel::Result<Reply> {
        let tz = &member.time_zone;
        let first_local = self.first.in_tz(tz)?;
        let check_in = create!(CheckIn {
            user_id: member.id,
            kind: CheckInKind::Reminder,
            text: Some(self.text.clone()),
            time: self.time,
            repeats: self.repeats,
            weekday: (self.repeats == Repeats::Weekly).then(|| i64::from(first_local.weekday().to_monday_one_offset())),
            enabled: true,
            confirmed: self.repeats == Repeats::Once,
            due_at: self.first,
            message_id: Some(message_id),
        })
        .await?;

        let clock = check_in.clock();
        let when = match self.repeats {
            Repeats::Once => {
                let today = laravel::now().in_tz(tz)?.date();
                let day = first_local.date();
                let day = if day == today {
                    "today".to_owned()
                } else if Some(day) == today.tomorrow().ok() {
                    "tomorrow".to_owned()
                } else {
                    first_local.strftime("on %A %-d %b").to_string()
                };

                return Ok(Reply::new(format!("I'll check in {day} at {clock}.")));
            }
            Repeats::Daily => "every day".to_owned(),
            Repeats::Weekly => first_local.strftime("every %A").to_string(),
        };

        Ok(Reply::new("").card(Card::Confirm(ConfirmCard {
            check_in_id: check_in.id,
            title: format!("Remind you {when} at {clock}?"),
            text: format!(
                "I'll say: \u{201c}{}\u{201d} You can turn it off in Settings.",
                self.text
            ),
            state: ConfirmState::Pending,
        })))
    }
}

fn instructions(member: &User, now: Timestamp) -> laravel::Result<String> {
    let local = now.in_tz(&member.time_zone)?;

    Ok(format!(
        "You are Gainsmith, a friendly coach in a gym tracker. It is {} in the Member's time zone. \
         When the Member asks to be reminded or checked on, call {SCHEDULE} with what to say then. \
         When they mention something worth asking about later, such as an injury or feeling ill, you may call it \
         once with repeats \"once\" to follow up, for example the next morning. Write the Check-in's text to the \
         Member, in their language, in one short sentence. If they didn't say when, ask in one short sentence \
         instead of calling the tool.",
        local.strftime("%A %Y-%m-%d %H:%M")
    ))
}

fn tool() -> Tool {
    Tool {
        name: SCHEDULE.into(),
        description: "Schedule a Check-in: a message posted into the Member's Thread at a time.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "What to say or ask then, written to the Member." },
                "time": { "type": "string", "description": "Local time of day, 24-hour HH:MM." },
                "date": {
                    "type": "string",
                    "description": "Local date of the first time, YYYY-MM-DD. Leave out for the next time the clock shows `time`."
                },
                "repeats": { "type": "string", "enum": ["once", "daily", "weekly"] }
            },
            "required": ["text", "time", "repeats"]
        }),
    }
}

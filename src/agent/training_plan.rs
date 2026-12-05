//! Reading a PT's Training Plan into Planned Days, and answering "What's today?" from it.

use serde_json::json;

use super::{Failure, Reply};
use crate::ai::{self, AiClient, Generation, Image, Tool};
use crate::day;
use crate::models::{
    AiConnection, AiUsage, Card, DayDraft, ExerciseTarget, Message, PlanCard, PlanCardState, PlanDraft, PlanSource,
    PlannedDay, PlannedDayCard, Purpose, TrainingPlan, User, weekday_name,
};

const SAVE_PLAN: &str = "save_training_plan";

const READER: &str = "You read a personal trainer's Training Plan for a gym tracker. The Member sends it as text or as a \
photo of a sheet, often in Vietnamese, where T2 to T7 mean Monday to Saturday and CN means Sunday. Call \
save_training_plan once with every training day you can read. Weekdays are 1 for Monday to 7 for Sunday; when the \
plan only numbers its days (Day 1, Day 2...), spread them over the week starting on Monday with a rest day between \
where they fit. Write `4x8` or `4 sets of 8` as sets 4 and reps 8; for a rep range use the top of the range. Leave \
weight_kg out for bodyweight or when no weight is given. Give the plan a short name from its day names, such as \
\"Push / Pull / Legs\". If the message holds no Training Plan, reply in one sentence and call nothing.";

const MOST_DAYS: usize = 7;
const MOST_EXERCISES: usize = 20;

/// Phrases that ask for today's Planned Day, so plain matching can answer without a model.
const TODAY: [&str; 9] = [
    "what's today",
    "whats today",
    "what is today",
    "today's plan",
    "todays plan",
    "today's workout",
    "what do i train today",
    "hôm nay tập gì",
    "hom nay tap gi",
];

pub fn asks_for_today(text: &str) -> bool {
    let text = text
        .trim()
        .trim_end_matches(['?', '!', '.'])
        .trim()
        .to_lowercase()
        .replace('’', "'");

    TODAY.contains(&text.as_str())
}

/// Has the main model read a plan from text, a photo or both. `None` when it finds no plan. The call is saved to
/// the usage estimate, against the message when the plan came from the Thread.
pub async fn read(
    ai: &dyn AiClient,
    connection: &AiConnection,
    text: &str,
    photo: Option<Image>,
    message_id: Option<i64>,
) -> Result<Option<PlanDraft>, Failure> {
    let mut message = ai::Message::user(if text.trim().is_empty() {
        "Here is my Training Plan."
    } else {
        text
    });
    if let Some(photo) = photo {
        message = message.image(photo);
    }
    let generation = Generation {
        system: READER.into(),
        messages: vec![message],
        tools: vec![save_plan_tool()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    AiUsage::record(
        connection.user_id,
        message_id,
        connection.provider,
        main_model,
        Purpose::Message,
        generated.usage,
    )
    .await?;

    Ok(generated
        .tool_calls
        .into_iter()
        .find(|call| call.name == SAVE_PLAN)
        .and_then(|call| serde_json::from_value::<PlanDraft>(call.arguments).ok())
        .and_then(tidy))
}

fn save_plan_tool() -> Tool {
    Tool {
        name: SAVE_PLAN.into(),
        description: "Saves the Training Plan read from the Member's message for them to confirm.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "A short name, such as \"Push / Pull / Legs\"." },
                "days": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "weekday": { "type": "integer", "minimum": 1, "maximum": 7 },
                            "name": { "type": "string", "description": "The day's name, such as \"Push\"." },
                            "exercises": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "name": { "type": "string" },
                                        "sets": { "type": "integer", "minimum": 1 },
                                        "reps": { "type": "integer", "minimum": 1 },
                                        "weight_kg": { "type": "number" }
                                    },
                                    "required": ["name", "sets", "reps"]
                                }
                            }
                        },
                        "required": ["weekday", "name", "exercises"]
                    }
                }
            },
            "required": ["name", "days"]
        }),
    }
}

/// Drops what the model got wrong in shape: empty names, impossible numbers, a weekday used twice.
fn tidy(draft: PlanDraft) -> Option<PlanDraft> {
    let mut days: Vec<DayDraft> = Vec::new();
    for day in draft.days {
        if !(1..=7).contains(&day.weekday) || days.iter().any(|kept| kept.weekday == day.weekday) {
            continue;
        }
        let exercises: Vec<ExerciseTarget> = day
            .exercises
            .into_iter()
            .filter_map(tidy_exercise)
            .take(MOST_EXERCISES)
            .collect();
        if exercises.is_empty() {
            continue;
        }
        days.push(DayDraft {
            weekday: day.weekday,
            name: short(&day.name, "Training day"),
            exercises,
        });
    }
    days.sort_by_key(|day| day.weekday);
    days.truncate(MOST_DAYS);
    if days.is_empty() {
        return None;
    }

    let fallback = days.iter().map(|day| day.name.as_str()).collect::<Vec<_>>().join(" / ");
    Some(PlanDraft {
        name: short(&draft.name, &fallback),
        days,
    })
}

fn tidy_exercise(exercise: ExerciseTarget) -> Option<ExerciseTarget> {
    let name = exercise.name.trim();
    if name.is_empty() || !(1..=20).contains(&exercise.sets) || !(1..=100).contains(&exercise.reps) {
        return None;
    }

    Some(ExerciseTarget {
        name: short(name, name),
        sets: exercise.sets,
        reps: exercise.reps,
        weight_kg: exercise.weight_kg.filter(|kg| *kg > 0.0 && *kg <= 500.0),
    })
}

fn short(text: &str, fallback: &str) -> String {
    let text = text.trim();
    let text = if text.is_empty() { fallback } else { text };

    text.chars().take(80).collect()
}

/// Reads a new plan from a Thread message and asks the Member to confirm it before it replaces the current one.
pub(super) async fn propose(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    photo: Option<Image>,
) -> Result<Reply, Failure> {
    let from_photo = photo.is_some();
    let Some(draft) = read(ai, connection, &subject.text, photo, Some(subject.id)).await? else {
        return Ok(Reply::new(if from_photo {
            "I couldn't read a Training Plan in that photo. Try a sharper, straight-on photo of the sheet, or type \
             each day on its own line."
        } else {
            "I couldn't find a Training Plan in that. Send each day with its exercises, one day per line, \
             like \"T2 Push: Bench press 60kg 4x8\"."
        }));
    };
    let current = TrainingPlan::current(member.id).await?;
    let (source, photo_path) = match &subject.photo_path {
        Some(path) if from_photo => (PlanSource::Photo, Some(path.clone())),
        _ => (PlanSource::Text, None),
    };
    let plan = TrainingPlan::save_draft(member.id, &draft, source, photo_path).await?;

    let text = match &current {
        Some(_) => "Here is the new plan as I read it. Confirm and I'll switch to it; past Workouts stay as they are.",
        None => "Here is your plan as I read it. Confirm and I'll compare each Workout with it.",
    };
    Ok(Reply::new(text).card(Card::Plan(PlanCard {
        training_plan_id: plan.id,
        name: plan.name.clone(),
        replaces: current.map(|current| current.name),
        days: plan.days().await?,
        state: PlanCardState::Pending,
    })))
}

/// The Planned Day for the Member's current Day, or a rest day.
pub(super) async fn today(member: &User) -> laravel::Result<Reply> {
    let Some(plan) = TrainingPlan::current(member.id).await? else {
        return Ok(Reply::new(
            "You don't have a Training Plan yet. Send me your PT's plan, as text or a photo, and I'll set it up.",
        ));
    };
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;

    let Some(planned_day) = PlannedDay::for_day(member.id, today).await? else {
        let next = plan
            .days()
            .await?
            .into_iter()
            .min_by_key(|day| (day.weekday - crate::models::weekday_of(today)).rem_euclid(7));
        let text = match next {
            Some(next) => format!(
                "Today is a rest day. Next up is {} on {}.",
                next.name,
                weekday_name(next.weekday)
            ),
            None => "Today is a rest day.".to_owned(),
        };
        return Ok(Reply::new(text));
    };

    let text = format!(
        "Today is {}: {}.",
        planned_day.name,
        planned_day
            .exercises
            .iter()
            .map(|exercise| exercise.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(Reply::new(text).card(Card::PlannedDay(PlannedDayCard {
        day: today,
        plan_name: plan.name,
        planned_day,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise(name: &str, sets: i64, reps: i64) -> ExerciseTarget {
        ExerciseTarget {
            name: name.into(),
            sets,
            reps,
            weight_kg: None,
        }
    }

    #[test]
    fn today_questions_need_no_model() {
        assert!(asks_for_today("What's today?"));
        assert!(asks_for_today("what’s today"));
        assert!(asks_for_today("Hôm nay tập gì?"));
        assert!(!asks_for_today("what's today's protein"));
    }

    #[test]
    fn tidy_keeps_one_day_per_weekday_and_drops_impossible_sets() {
        let draft = PlanDraft {
            name: " ".into(),
            days: vec![
                DayDraft {
                    weekday: 3,
                    name: "Pull".into(),
                    exercises: vec![exercise("Deadlift", 3, 5)],
                },
                DayDraft {
                    weekday: 1,
                    name: "Push".into(),
                    exercises: vec![
                        exercise("Bench press", 4, 8),
                        exercise("", 3, 10),
                        exercise("Dips", 0, 12),
                    ],
                },
                DayDraft {
                    weekday: 1,
                    name: "Again".into(),
                    exercises: vec![exercise("Curl", 3, 12)],
                },
                DayDraft {
                    weekday: 9,
                    name: "Nowhere".into(),
                    exercises: vec![exercise("Curl", 3, 12)],
                },
            ],
        };

        let tidied = tidy(draft).expect("a plan");
        assert_eq!(tidied.name, "Push / Pull");
        assert_eq!(tidied.days.iter().map(|day| day.weekday).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(tidied.days[0].exercises, [exercise("Bench press", 4, 8)]);
    }
}

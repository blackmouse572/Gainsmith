//! Workouts: "bench 80x8x3" or "squat 60 for 8, 8, 7, knee felt tight" become sets of weight × reps on the
//! Member's own Exercises.

use laravel::db;
use laravel::model::create;
use laravel::time::civil;
use serde::Deserialize;
use serde_json::json;

use super::{CONFIDENT, Failure, Reply};
use crate::ai::{self, AiClient, AiError, Decision, Generation, Tool};
use crate::day;
use crate::models::{
    Activity, AiConnection, Card, DayOutline, Exercise, ExerciseTarget, PlannedDay, PlannedProgress, Subject, User,
    Workout, WorkoutCard, WorkoutCardExercise, WorkoutCardSet, WorkoutSet,
};

const MOST_REPS: i64 = 100;
const MOST_SETS: i64 = 20;
const HEAVIEST_KG: f64 = 500.0;
const NEW: &str = "new";

const READER: &str = "You read workout logs for a gym tracker. Call log_workout once with every exercise the Member \
did, named in the Member's own words and language. Give every set its weight in kg (null for bodyweight) and its reps, \
and expand shorthand: \"80x8x3\" is three sets of 80 kg for 8 reps, \"60 for 8, 8, 7\" is three sets of 60 kg. \
Put anything that is not a set, such as how it felt, in note.";

/// What the Member did, as they wrote it, before names are matched to Exercises.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Logged {
    pub exercises: Vec<Line>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub sets: Vec<Set>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub weight_kg: Option<f64>,
    pub reps: i64,
}

/// Plain matching: the whole message is set notation on Exercises the Member already has, so no model is needed.
pub async fn is_known(member_id: i64, text: &str) -> laravel::Result<bool> {
    let Some(logged) = parse(text) else {
        return Ok(false);
    };
    for line in &logged.exercises {
        if Exercise::find_by_name(member_id, &line.name).await?.is_none() {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Reads the sets with plain matching first, then the main model, matches each name to an Exercise and records it.
pub async fn log(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    text: &str,
    message_id: i64,
) -> Result<Reply, Failure> {
    let logged = match parse(text) {
        Some(logged) => logged,
        None => match extract(ai, connection, text).await? {
            Some(logged) => logged,
            None => {
                return Ok(Reply::new(
                    "I couldn't read the sets. Try it like \"bench 80x8x3\" or \"squat 60 for 8, 8, 7\".",
                ));
            }
        },
    };

    let mut exercises = Vec::with_capacity(logged.exercises.len());
    for line in logged.exercises {
        let (exercise, new) = resolve(ai, connection, member.id, &line.name).await?;
        exercises.push((exercise, new, line.sets));
    }

    Ok(record(member, message_id, exercises, logged.note).await?)
}

/// Plain set notation, one or more Exercises split by new lines or semicolons. `None` when any part is unclear.
pub fn parse(text: &str) -> Option<Logged> {
    let mut logged = Logged::default();
    let mut notes = Vec::new();

    for part in text.split(['\n', ';']).flat_map(|line| line.split(',')) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some(digit) = part.find(|c: char| c.is_ascii_digit()) else {
            notes.push(part);
            continue;
        };
        if !notes.is_empty() {
            return None;
        }

        let (name, sets) = part.split_at(digit);
        let name = name.trim().trim_end_matches([':', '-']).trim();
        if name.chars().any(char::is_alphabetic) {
            logged.exercises.push(Line {
                name: name.to_owned(),
                sets: Vec::new(),
            });
        } else if !name.is_empty() {
            return None;
        }
        let line = logged.exercises.last_mut()?;
        read_sets(sets, line)?;
    }

    if logged.exercises.is_empty() || logged.exercises.iter().any(|line| line.sets.is_empty()) {
        return None;
    }
    if !notes.is_empty() {
        logged.note = Some(notes.join(", "));
    }

    Some(logged)
}

/// "80x8x3", "80 kg x 8", "60 for 8", or a bare "8" that repeats the weight before it.
fn read_sets(text: &str, line: &mut Line) -> Option<()> {
    let text = text.to_lowercase().replace(['×', '*'], "x").replace("kg", " ");
    let text = text.trim_end_matches("reps").trim_end_matches("rep").trim();

    if let Some((weight, reps)) = text.split_once(" for ") {
        line.sets.push(set(Some(weight_of(weight)?), reps_of(reps)?)?);
        return Some(());
    }
    if text.contains('x') {
        let parts: Vec<&str> = text.split('x').map(str::trim).collect();
        let (weight, reps, times) = match parts.as_slice() {
            [weight, reps] => (weight_of(weight)?, reps_of(reps)?, 1),
            [weight, reps, times] => (weight_of(weight)?, reps_of(reps)?, reps_of(times)?),
            _ => return None,
        };
        if times > MOST_SETS {
            return None;
        }
        for _ in 0..times {
            line.sets.push(set(Some(weight), reps)?);
        }
        return Some(());
    }

    let previous = line.sets.last()?;
    line.sets.push(set(previous.weight_kg, reps_of(text)?)?);
    Some(())
}

fn set(weight_kg: Option<f64>, reps: i64) -> Option<Set> {
    let sensible = (1..=MOST_REPS).contains(&reps) && weight_kg.is_none_or(|kg| (0.0..=HEAVIEST_KG).contains(&kg));

    sensible.then_some(Set { weight_kg, reps })
}

fn weight_of(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

fn reps_of(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

#[derive(Deserialize)]
struct ToolWorkout {
    #[serde(default)]
    exercises: Vec<ToolExercise>,
    note: Option<String>,
}

#[derive(Deserialize)]
struct ToolExercise {
    name: String,
    #[serde(default)]
    sets: Vec<ToolSet>,
}

#[derive(Deserialize)]
struct ToolSet {
    weight_kg: Option<f64>,
    reps: f64,
}

/// The main model reads what plain matching couldn't, through the log_workout tool.
async fn extract(ai: &dyn AiClient, connection: &AiConnection, text: &str) -> Result<Option<Logged>, AiError> {
    let generation = Generation {
        system: READER.into(),
        messages: vec![ai::Message::user(text)],
        tools: vec![log_workout()],
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;

    let Some(call) = generated.tool_calls.into_iter().find(|call| call.name == "log_workout") else {
        return Ok(None);
    };
    let Ok(workout) = serde_json::from_value::<ToolWorkout>(call.arguments) else {
        return Ok(None);
    };

    let exercises: Option<Vec<Line>> = workout
        .exercises
        .into_iter()
        .filter(|exercise| !exercise.name.trim().is_empty())
        .map(|exercise| {
            let sets: Option<Vec<Set>> = exercise
                .sets
                .into_iter()
                .map(|tool_set| set(tool_set.weight_kg, tool_set.reps.round() as i64))
                .collect();
            let sets = sets.filter(|sets| !sets.is_empty() && sets.len() <= MOST_SETS as usize * 3)?;

            Some(Line {
                name: exercise.name.trim().to_owned(),
                sets,
            })
        })
        .collect();
    let Some(exercises) = exercises.filter(|exercises| !exercises.is_empty()) else {
        return Ok(None);
    };

    Ok(Some(Logged {
        exercises,
        note: workout
            .note
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty()),
    }))
}

fn log_workout() -> Tool {
    Tool {
        name: "log_workout".into(),
        description: "Log the exercises and sets the Member did.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "exercises": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "The exercise as the Member wrote it." },
                            "sets": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "weight_kg": { "type": ["number", "null"] },
                                        "reps": { "type": "integer" }
                                    },
                                    "required": ["weight_kg", "reps"]
                                }
                            }
                        },
                        "required": ["name", "sets"]
                    }
                },
                "note": { "type": ["string", "null"], "description": "Anything that is not a set." }
            },
            "required": ["exercises", "note"]
        }),
    }
}

/// Plain matching on names and aliases first, then the decision model choosing among the Member's Exercises plus
/// "new". A name the models place on an Exercise becomes one of its aliases; anything else is a new Exercise.
async fn resolve(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member_id: i64,
    name: &str,
) -> Result<(Exercise, bool), Failure> {
    if let Some(exercise) = Exercise::find_by_name(member_id, name).await? {
        return Ok((exercise, false));
    }

    let existing = Exercise::of(member_id).await?;
    if existing.is_empty() {
        return Ok((Exercise::create_named(member_id, name).await?, true));
    }

    let mut decision = Decision::new("Which of the Member's Exercises is this, or is it a new one?").context(name);
    for exercise in &existing {
        let aliases = exercise.aliases().await?;
        decision = decision.option(
            &key(exercise),
            &format!("{} (also written: {})", exercise.name, aliases.join(", ")),
        );
    }
    let decision = decision.option(NEW, "A different exercise from all of these.");

    let picked = pick(ai, connection, &decision).await?;
    match existing
        .into_iter()
        .find(|exercise| picked.as_deref() == Some(key(exercise).as_str()))
    {
        Some(exercise) => {
            exercise.add_alias(name).await?;
            Ok((exercise, false))
        }
        None => Ok((Exercise::create_named(member_id, name).await?, true)),
    }
}

fn key(exercise: &Exercise) -> String {
    format!("exercise_{}", exercise.id)
}

/// The decision model's confident choice, cascading to the main model when it is unsure.
async fn pick(ai: &dyn AiClient, connection: &AiConnection, decision: &Decision) -> Result<Option<String>, AiError> {
    let decision_model = connection.decision_model.as_deref().unwrap_or_default();
    let main_model = connection.main_model.as_deref().unwrap_or_default();

    let mut tries = vec![(connection.decision_credentials(), decision_model)];
    if main_model != decision_model {
        tries.push((connection.credentials(), main_model));
    }
    for (credentials, model) in tries {
        let decided = ai.decide(&credentials, model, decision).await?;
        if let Some(decided) = decided.filter(|decided| decided.confidence() >= CONFIDENT) {
            return Ok(Some(decided.choice));
        }
    }

    Ok(None)
}

/// Records the Workout, its sets and its Activity item together, then describes it as text and a Workout Card.
async fn record(
    member: &User,
    message_id: i64,
    exercises: Vec<(Exercise, bool, Vec<Set>)>,
    note: Option<String>,
) -> laravel::Result<Reply> {
    let performed_at = laravel::now().timestamp();
    let today = day::of(performed_at, &member.time_zone)?;
    let planned_day = PlannedDay::for_day(member.id, today).await?;
    let summary = format!(
        "Workout: {}",
        exercises
            .iter()
            .map(|(exercise, _, sets)| format!("{} {}", exercise.name, plural(sets.len(), "set")))
            .collect::<Vec<_>>()
            .join(", ")
    );

    let (workout, activity) = db::transaction(async |_tx| {
        let workout = create!(Workout {
            user_id: member.id,
            message_id: Some(message_id),
            note: note.clone(),
            planned_day_id: planned_day.as_ref().map(|planned| planned.id),
            performed_at,
        })
        .await?;
        let mut position = 0;
        for (exercise, _, sets) in &exercises {
            for set in sets {
                position += 1;
                create!(WorkoutSet {
                    workout_id: workout.id,
                    exercise_id: exercise.id,
                    position,
                    weight_kg: set.weight_kg,
                    reps: set.reps,
                })
                .await?;
            }
        }
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(message_id),
            subject_type: Subject::Workout,
            subject_id: workout.id,
            summary,
        })
        .await?;

        Ok((workout, activity))
    })
    .await?;

    let targets = match &planned_day {
        Some(planned) => targets_of(member.id, planned).await?,
        None => Vec::new(),
    };
    let planned = match &planned_day {
        Some(planned) => Some(PlannedProgress {
            name: planned.name.clone(),
            total: targets.len(),
            left: left_today(member, planned.id, today, &targets).await?,
        }),
        None => None,
    };

    let card = WorkoutCard {
        activity_id: activity.id,
        workout_id: workout.id,
        time: day::clock(performed_at, &member.time_zone)?,
        day: today,
        exercises: exercises
            .into_iter()
            .map(|(exercise, new, sets)| WorkoutCardExercise {
                target: targets
                    .iter()
                    .find(|(id, _)| *id == Some(exercise.id))
                    .map(|(_, target)| target.clone()),
                exercise_id: exercise.id,
                name: exercise.name,
                new,
                sets: sets
                    .into_iter()
                    .map(|set| WorkoutCardSet {
                        weight_kg: set.weight_kg,
                        reps: set.reps,
                    })
                    .collect(),
            })
            .collect(),
        note,
        planned,
        undone: false,
    };

    Ok(Reply::new(text(&card)).card(Card::Workout(card)))
}

/// Each planned Exercise with the Member's Exercise it names, when they have logged one by that name.
async fn targets_of(member_id: i64, planned: &DayOutline) -> laravel::Result<Vec<(Option<i64>, ExerciseTarget)>> {
    let mut targets = Vec::with_capacity(planned.exercises.len());
    for target in &planned.exercises {
        let exercise = Exercise::find_by_name(member_id, &target.name).await?;
        targets.push((exercise.map(|exercise| exercise.id), target.clone()));
    }

    Ok(targets)
}

/// The planned Exercises that no Workout on this Planned Day has done yet today, this one included.
async fn left_today(
    member: &User,
    planned_day_id: i64,
    today: civil::Date,
    targets: &[(Option<i64>, ExerciseTarget)],
) -> laravel::Result<Vec<ExerciseTarget>> {
    let workout_ids: Vec<i64> = Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .filter(Workout::planned_day_id.eq(planned_day_id))
        .filter(Workout::performed_at.ge(day::starts_at(today, &member.time_zone)?))
        .get()
        .await?
        .into_iter()
        .map(|workout| workout.id)
        .collect();
    let done: Vec<i64> = WorkoutSet::query()
        .filter(WorkoutSet::workout_id.is_in(workout_ids))
        .get()
        .await?
        .into_iter()
        .map(|set| set.exercise_id)
        .collect();

    Ok(targets
        .iter()
        .filter(|(id, _)| !id.is_some_and(|id| done.contains(&id)))
        .map(|(_, target)| target.clone())
        .collect())
}

fn text(card: &WorkoutCard) -> String {
    let done: Vec<String> = card
        .exercises
        .iter()
        .map(|exercise| format!("{} of {}", plural(exercise.sets.len(), "set"), exercise.name))
        .collect();
    let mut text = format!("Logged {}.", sentence(&done));

    let new: Vec<String> = card
        .exercises
        .iter()
        .filter(|exercise| exercise.new)
        .map(|exercise| exercise.name.clone())
        .collect();
    match new.len() {
        0 => {}
        1 => text.push_str(&format!(" {} is a new Exercise.", new[0])),
        _ => text.push_str(&format!(" {} are new Exercises.", sentence(&new))),
    }

    if let Some(planned) = &card.planned {
        let left: Vec<String> = planned.left.iter().map(|target| target.name.clone()).collect();
        match left.len() {
            0 => text.push_str(&format!(" That's everything planned for {}.", planned.name)),
            _ => text.push_str(&format!(" Still planned for {}: {}.", planned.name, sentence(&left))),
        }
    }

    text
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// "a", "a and b", "a, b and c".
fn sentence(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(line: &Line) -> Vec<(Option<f64>, i64)> {
        line.sets.iter().map(|set| (set.weight_kg, set.reps)).collect()
    }

    #[test]
    fn weight_reps_and_sets_shorthand() {
        let logged = parse("bench 80x8x3").unwrap();

        assert_eq!(logged.exercises[0].name, "bench");
        assert_eq!(sets(&logged.exercises[0]), [(Some(80.0), 8); 3]);
        assert_eq!(logged.note, None);
    }

    #[test]
    fn a_weight_for_several_reps_with_a_note() {
        let logged = parse("squat 60 for 8, 8, 7, knee felt tight").unwrap();

        assert_eq!(logged.exercises[0].name, "squat");
        assert_eq!(
            sets(&logged.exercises[0]),
            [(Some(60.0), 8), (Some(60.0), 8), (Some(60.0), 7)]
        );
        assert_eq!(logged.note.as_deref(), Some("knee felt tight"));
    }

    #[test]
    fn several_exercises_and_written_out_sets() {
        let logged = parse("Đẩy ngực 80kg × 8, 82.5x6\nOHP: 40x8x2; BB row 60 kg x 10").unwrap();

        let names: Vec<&str> = logged.exercises.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["Đẩy ngực", "OHP", "BB row"]);
        assert_eq!(sets(&logged.exercises[0]), [(Some(80.0), 8), (Some(82.5), 6)]);
        assert_eq!(sets(&logged.exercises[1]).len(), 2);
        assert_eq!(sets(&logged.exercises[2]), [(Some(60.0), 10)]);
    }

    #[test]
    fn anything_unclear_is_left_to_the_model() {
        assert_eq!(parse("62.3"), None);
        assert_eq!(parse("bench 80"), None);
        assert_eq!(parse("2 eggs and toast"), None);
        assert_eq!(parse("did legs today"), None);
        assert_eq!(parse("pull ups 10, 8, 8"), None);
        assert_eq!(parse("bench 80x8x50"), None);
    }
}

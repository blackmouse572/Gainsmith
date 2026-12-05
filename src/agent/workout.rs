//! Workouts: "bench 80x8x3", "squat 60 for 8, 8, 7, knee felt tight" or just "đẩy ngực, kéo xô, leg extension"
//! become the Member's own Exercises, with sets of weight × reps when they give them. Exercises named without sets
//! are kept on the Workout, and the Member's next sets for them fill them in.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};
use serde::Deserialize;
use serde_json::json;

use super::{CONFIDENT, Failure, Reply, record_usage};
use crate::ai::{self, AiClient, Decision, Generation, Tool};
use crate::day;
use crate::models::{
    Action, Activity, AiConnection, Card, DayOutline, Exercise, Language, Message, PlannedDay, PlannedProgress,
    Snapshot, Subject, Units, User, Workout, WorkoutCard, WorkoutCardExercise, WorkoutCardSet, WorkoutSet, kilograms,
};

const MOST_REPS: i64 = 100;
const MOST_SETS: i64 = 20;
const HEAVIEST_KG: f64 = 500.0;
const NEW: &str = "new";
/// How long Exercises named without sets wait for the Member to fill them in.
const FILL_IN_HOURS: i64 = 12;

const READER: &str = "You log workouts for a gym tracker. The Member writes in Vietnamese, English or a mix, often \
as a quick list, with typos, gym slang, or a description of a machine instead of its name. Work out which exercise \
each line is, the way an experienced coach would, and call log_workout once with every exercise they did.

For each exercise give `name`: its standard gym name in English, in title case, like Bench Press, Lat Pulldown, \
Leg Extension, Hip Thrust or Hip Abduction Machine. Translate Vietnamese (\"đẩy ngực\" is Bench Press, \"kéo xô\" is \
Lat Pulldown, \"đá đùi\" is Leg Extension), fix typos (\"leg expendtion\" is Leg Extension, \"hip crush\" is Hip \
Thrust) and name the machine they describe (\"máy mà cái chân xoạc sang 2 bên\" is Hip Abduction Machine). When one \
of the Member's own Exercises is the same movement, use its name exactly. Put the Member's own words in `written`.

Give the sets only when the Member gives them: weight in kg (null for bodyweight) and reps, with shorthand expanded \
(\"80x8x3\" is three sets of 80 kg for 8 reps, \"60 for 8, 8, 7\" is three sets of 60 kg). When they only name an \
exercise, leave its sets empty and never invent any. Put anything that is not a set, such as how it felt, in note.

Write `reply`, what you say back: one or two short sentences, like an upbeat \
gym buddy with a bit of personality and humour (match their tone, at most one emoji). Say what you logged in plain \
words. When some exercises have no sets, log them anyway and ask for the sets in one easy question, with an example \
in their words like \"đẩy ngực 60x10x3\". Never lecture.";

/// What the Member did, as they wrote it, before names are matched to Exercises.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Logged {
    pub exercises: Vec<Line>,
    pub note: Option<String>,
    /// When the Member did it.
    pub when: day::When,
    /// What the main model says back, in the Member's language.
    pub reply: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The standard name, or the Member's words when plain matching read them.
    pub name: String,
    /// The Member's own words, when the model named the Exercise differently.
    pub written: Option<String>,
    /// Empty when the Member named the Exercise without its sets.
    pub sets: Vec<Set>,
}

impl Line {
    fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.written.as_deref())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub weight_kg: Option<f64>,
    pub reps: i64,
}

/// A logged line matched to one of the Member's Exercises.
struct Done {
    exercise: Exercise,
    new: bool,
    sets: Vec<Set>,
}

/// Plain matching: the whole message is set notation on Exercises the Member already has, so no model is needed.
pub async fn is_known(member_id: i64, text: &str) -> laravel::Result<bool> {
    match parse(text) {
        Some(logged) => knows_all(member_id, &logged).await,
        None => Ok(false),
    }
}

async fn knows_all(member_id: i64, logged: &Logged) -> laravel::Result<bool> {
    for line in &logged.exercises {
        if Exercise::find_by_name(member_id, &line.name).await?.is_none() {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Reads plain set notation on known Exercises without a model; anything else goes to the main model, which names
/// each Exercise properly. Then matches each name to an Exercise and records it.
pub async fn log(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
) -> Result<Reply, Failure> {
    let (text, message_id) = (subject.text.as_str(), subject.id);
    let vietnamese = member.language == Language::Vi;
    let plain = match parse(text) {
        Some(logged) if knows_all(member.id, &logged).await? => Some(in_kilograms(logged, member.units, text)),
        _ => None,
    };
    let logged = match plain {
        Some(logged) => logged,
        None => match extract(ai, connection, member, text, message_id).await? {
            Read::Logged(logged) => logged,
            Read::Said(said) => return Ok(Reply::new(said)),
            Read::Nothing => return Ok(Reply::new(unreadable(vietnamese))),
        },
    };
    let Some(performed_at) = logged
        .when
        .picked(subject.logged_at)
        .moment(laravel::now().timestamp(), &member.time_zone)?
    else {
        return Ok(Reply::new(day::TOO_FAR_BACK));
    };

    let mut done: Vec<Done> = Vec::with_capacity(logged.exercises.len());
    for line in logged.exercises {
        let (exercise, new) = resolve(ai, connection, member.id, message_id, &line).await?;
        match done.iter_mut().find(|done| done.exercise.id == exercise.id) {
            Some(same) => same.sets.extend(line.sets),
            None => done.push(Done {
                exercise,
                new,
                sets: line.sets,
            }),
        }
    }

    let said = Said {
        reply: logged.reply,
        vietnamese,
    };
    Ok(record(member, message_id, done, logged.note, performed_at, said).await?)
}

fn unreadable(vietnamese: bool) -> &'static str {
    if vietnamese {
        "Ơ, mình chưa đọc ra bạn tập bài gì 😅 Cứ liệt kê tên bài là được, kiểu \"đẩy ngực, kéo xô\", có số thì \
         thêm vào như \"đẩy ngực 60x10x3\"."
    } else {
        "Hmm, I couldn't tell which exercises you did 😅 Just list them, like \"bench, lat pulldown\", and add sets \
         when you have them, like \"bench 80x8x3\"."
    }
}

/// Plain notation is in the Member's units: pounds unless they are metric or wrote "kg".
fn in_kilograms(mut logged: Logged, units: Units, text: &str) -> Logged {
    if units == Units::Metric || text.to_lowercase().contains("kg") {
        return logged;
    }
    for set in logged.exercises.iter_mut().flat_map(|line| line.sets.iter_mut()) {
        set.weight_kg = set.weight_kg.map(|pounds| (kilograms(pounds) * 100.0).round() / 100.0);
    }

    logged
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
                written: None,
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
    #[serde(default)]
    days_ago: Option<i64>,
    #[serde(default)]
    time: Option<String>,
    #[serde(default)]
    reply: Option<String>,
}

#[derive(Deserialize)]
struct ToolExercise {
    name: String,
    #[serde(default)]
    written: Option<String>,
    #[serde(default)]
    sets: Vec<ToolSet>,
}

#[derive(Deserialize)]
struct ToolSet {
    weight_kg: Option<f64>,
    reps: f64,
}

/// What the main model made of the message.
enum Read {
    Logged(Logged),
    /// It answered in words instead, such as a question back.
    Said(String),
    Nothing,
}

/// The main model reads the log through the log_workout tool, naming each Exercise properly.
async fn extract(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    text: &str,
    message_id: i64,
) -> Result<Read, Failure> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    let mut system = format!(
        "{READER}\n\nToday is {}. When the Member trained on an earlier day, like \"yesterday\" or \"hôm qua\", set \
         days_ago. When they say what time, like \"at 18:00\" or \"lúc 6h chiều\", set time.",
        today.strftime("%A %-d %B %Y")
    );
    if member.units != Units::Metric {
        system.push_str(" The Member counts loads in pounds unless they write kg: convert every weight to kg.");
    }
    system.push_str(&format!(
        "\n\nWrite `reply` in {}, whatever language the Member writes in.",
        member.language.name()
    ));
    let known: Vec<String> = Exercise::of(member.id)
        .await?
        .into_iter()
        .map(|exercise| exercise.name)
        .collect();
    if !known.is_empty() {
        system.push_str(&format!("\n\nThe Member's Exercises so far: {}.", known.join(", ")));
    }
    let generation = Generation {
        system,
        messages: vec![ai::Message::user(text)],
        tools: vec![log_workout()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    record_usage(connection, member.id, message_id, main_model, generated.usage).await?;

    let said = generated.text.trim().to_owned();
    let workout = generated
        .tool_calls
        .into_iter()
        .find(|call| call.name == "log_workout")
        .and_then(|call| serde_json::from_value::<ToolWorkout>(call.arguments).ok());
    let Some(workout) = workout else {
        return Ok(if said.is_empty() {
            Read::Nothing
        } else {
            Read::Said(said)
        });
    };

    let exercises: Vec<Line> = workout
        .exercises
        .into_iter()
        .filter(|exercise| !exercise.name.trim().is_empty())
        .map(|exercise| {
            let mut sets: Vec<Set> = exercise
                .sets
                .into_iter()
                .filter_map(|tool_set| set(tool_set.weight_kg, tool_set.reps.round() as i64))
                .collect();
            sets.truncate(MOST_SETS as usize * 3);
            let name = exercise.name.trim().to_owned();
            let written = exercise
                .written
                .map(|written| written.trim().to_owned())
                .filter(|written| !written.is_empty() && *written != name);

            Line { name, written, sets }
        })
        .collect();
    if exercises.is_empty() {
        return Ok(if said.is_empty() {
            Read::Nothing
        } else {
            Read::Said(said)
        });
    }

    let reply = workout
        .reply
        .map(|reply| reply.trim().to_owned())
        .filter(|reply| !reply.is_empty())
        .or((!said.is_empty()).then_some(said));

    Ok(Read::Logged(Logged {
        exercises,
        note: workout
            .note
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty()),
        when: day::When::days_back(workout.days_ago.unwrap_or_default())
            .at_clock(workout.time.as_deref().and_then(day::clock_in)),
        reply,
    }))
}

fn log_workout() -> Tool {
    Tool {
        name: "log_workout".into(),
        description: "Log the exercises the Member did, with their sets when given.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "exercises": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "The standard gym name in English, like Bench Press." },
                            "written": { "type": "string", "description": "The exercise in the Member's own words." },
                            "sets": {
                                "type": "array",
                                "description": "Only the sets the Member gave. Empty when they only named the exercise.",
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
                        "required": ["name", "written", "sets"]
                    }
                },
                "note": { "type": ["string", "null"], "description": "Anything that is not a set." },
                "days_ago": { "type": "integer", "description": "0 when done today, 1 for yesterday, and so on." },
                "time": { "type": "string", "description": "The time of day, as HH:MM in 24 hours, only when the Member says it." },
                "reply": { "type": "string", "description": "What you say back to the Member, in their language." }
            },
            "required": ["exercises", "note", "reply"]
        }),
    }
}

/// Plain matching on every name the line has first, then the decision model choosing among the Member's Exercises
/// plus "new". The names a line carries become aliases of its Exercise, so the same words match plainly next time.
async fn resolve(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member_id: i64,
    message_id: i64,
    line: &Line,
) -> Result<(Exercise, bool), Failure> {
    for name in line.names() {
        if let Some(exercise) = Exercise::find_by_name(member_id, name).await? {
            remember_names(&exercise, line).await?;
            return Ok((exercise, false));
        }
    }

    let existing = Exercise::of(member_id).await?;
    if existing.is_empty() {
        return Ok((create(member_id, line).await?, true));
    }

    let context = match &line.written {
        Some(written) => format!("{} (the Member wrote \"{written}\")", line.name),
        None => line.name.clone(),
    };
    let mut decision = Decision::new(
        "Which of the Member's Exercises is this, or is it a new one? The same movement is the same Exercise \
         however it is written: Vietnamese or English, short, misspelled or described.",
    )
    .context(&context);
    for exercise in &existing {
        let aliases = exercise.aliases().await?;
        decision = decision.option(
            &key(exercise),
            &format!("{} (also written: {})", exercise.name, aliases.join(", ")),
        );
    }
    let decision = decision.option(NEW, "A different exercise from all of these.");

    let picked = pick(ai, connection, member_id, message_id, &decision).await?;
    match existing
        .into_iter()
        .find(|exercise| picked.as_deref() == Some(key(exercise).as_str()))
    {
        Some(exercise) => {
            remember_names(&exercise, line).await?;
            Ok((exercise, false))
        }
        None => Ok((create(member_id, line).await?, true)),
    }
}

async fn create(member_id: i64, line: &Line) -> laravel::Result<Exercise> {
    let exercise = Exercise::create_named(member_id, &line.name).await?;
    remember_names(&exercise, line).await?;

    Ok(exercise)
}

async fn remember_names(exercise: &Exercise, line: &Line) -> laravel::Result<()> {
    for name in line.names() {
        exercise.add_alias(name).await?;
    }

    Ok(())
}

fn key(exercise: &Exercise) -> String {
    format!("exercise_{}", exercise.id)
}

/// The decision model's confident choice, cascading to the main model when it is unsure.
async fn pick(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member_id: i64,
    message_id: i64,
    decision: &Decision,
) -> Result<Option<String>, Failure> {
    let decision_model = connection.decision_model.as_deref().unwrap_or_default();
    let main_model = connection.main_model.as_deref().unwrap_or_default();

    let mut tries = vec![(connection.decision_credentials(), decision_model)];
    if main_model != decision_model {
        tries.push((connection.credentials(), main_model));
    }
    for (credentials, model) in tries {
        let decided = ai.decide(&credentials, model, decision).await?;
        if let Some(decided) = &decided {
            record_usage(connection, member_id, message_id, model, decided.usage).await?;
        }
        if let Some(decided) = decided.filter(|decided| decided.confidence() >= CONFIDENT) {
            return Ok(Some(decided.choice));
        }
    }

    Ok(None)
}

/// How the reply is worded: the main model's own words, or plain text in the Member's language.
struct Said {
    reply: Option<String>,
    vietnamese: bool,
}

/// Records the Workout, its sets and its Activity item together, then describes it as text and a Workout Card.
/// Sets for Exercises a recent Workout named without sets fill that Workout in instead of starting a new one.
async fn record(
    member: &User,
    message_id: i64,
    done: Vec<Done>,
    note: Option<String>,
    performed_at: Timestamp,
    said: Said,
) -> laravel::Result<Reply> {
    let summary = summary(&done);
    let (workout, activity) = match waiting_for_sets(member, &done, performed_at).await? {
        Some(workout) => fill_in(member, message_id, workout, &done, note, summary).await?,
        None => start(member, message_id, &done, note, performed_at, summary).await?,
    };

    let exercises = card_exercises(&workout, &done).await?;
    let planned_day = match workout.planned_day_id {
        Some(id) => PlannedDay::find(id).await?,
        None => None,
    };
    let planned = match planned_day {
        Some(planned_day) => Some(progress(member, &planned_day.outline().await?, &workout, &exercises).await?),
        None => None,
    };
    let card = WorkoutCard {
        activity_id: activity.id,
        workout_id: workout.id,
        time: day::clock(workout.performed_at, &member.time_zone)?,
        day: day::of(workout.performed_at, &member.time_zone)?,
        exercises,
        note: workout.note.clone(),
        planned,
        at: None,
        undone: false,
    };

    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    Ok(Reply::new(text(&card, said, today)).card(Card::Workout(card)))
}

fn summary(done: &[Done]) -> String {
    format!(
        "Workout: {}",
        done.iter()
            .map(|done| match done.sets.len() {
                0 => format!("{} (sets to come)", done.exercise.name),
                count => format!("{} {}", done.exercise.name, plural(count, "set")),
            })
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The Member's latest Workout on the same Day, from the last few hours, that named one of these Exercises
/// without sets and now gets them.
async fn waiting_for_sets(member: &User, done: &[Done], performed_at: Timestamp) -> laravel::Result<Option<Workout>> {
    let with_sets: Vec<i64> = done
        .iter()
        .filter(|done| !done.sets.is_empty())
        .map(|done| done.exercise.id)
        .collect();
    if with_sets.is_empty() {
        return Ok(None);
    }

    let day = day::of(performed_at, &member.time_zone)?;
    let recent = Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .filter(Workout::created_at.gt(laravel::now().timestamp().minus(FILL_IN_HOURS.hours())))
        .order_by(Workout::created_at.desc())
        .get()
        .await?;
    for workout in recent {
        if day::of(workout.performed_at, &member.time_zone)? != day {
            continue;
        }
        let waiting = WorkoutSet::query()
            .filter(WorkoutSet::workout_id.eq(workout.id))
            .filter(WorkoutSet::reps.is_null())
            .filter(WorkoutSet::exercise_id.is_in(with_sets.clone()))
            .first()
            .await?;
        if waiting.is_some() {
            return Ok(Some(workout));
        }
    }

    Ok(None)
}

async fn start(
    member: &User,
    message_id: i64,
    done: &[Done],
    note: Option<String>,
    performed_at: Timestamp,
    summary: String,
) -> laravel::Result<(Workout, Activity)> {
    let planned_day = PlannedDay::for_day(member.id, day::of(performed_at, &member.time_zone)?).await?;

    db::transaction(async |_tx| {
        let workout = create!(Workout {
            user_id: member.id,
            message_id: Some(message_id),
            note: note.clone(),
            planned_day_id: planned_day.as_ref().map(|planned_day| planned_day.id),
            performed_at,
        })
        .await?;
        let mut position = 0;
        for done in done {
            add_rows(workout.id, done, &mut position).await?;
        }
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(message_id),
            subject_type: Subject::Workout,
            subject_id: workout.id,
            summary: summary.clone(),
        })
        .await?;

        Ok((workout, activity))
    })
    .await
}

/// Puts the sets in place of the Exercises waiting for them, adds anything else to the same Workout, and keeps the
/// Workout as it was so Undo can put it back.
async fn fill_in(
    member: &User,
    message_id: i64,
    mut workout: Workout,
    done: &[Done],
    note: Option<String>,
    summary: String,
) -> laravel::Result<(Workout, Activity)> {
    let before = Snapshot::of_workout(&workout).await?;
    let rows = WorkoutSet::query()
        .filter(WorkoutSet::workout_id.eq(workout.id))
        .get()
        .await?;
    let mut position = rows.iter().map(|row| row.position).max().unwrap_or_default();

    db::transaction(async |_tx| {
        for done in done {
            let on_workout = rows.iter().any(|row| row.exercise_id == done.exercise.id);
            if done.sets.is_empty() && on_workout {
                continue;
            }
            WorkoutSet::query()
                .filter(WorkoutSet::workout_id.eq(workout.id))
                .filter(WorkoutSet::exercise_id.eq(done.exercise.id))
                .filter(WorkoutSet::reps.is_null())
                .delete()
                .await?;
            add_rows(workout.id, done, &mut position).await?;
        }
        if let Some(note) = &note {
            let note = match &workout.note {
                Some(earlier) => format!("{earlier}; {note}"),
                None => note.clone(),
            };
            laravel::model::update!(workout { note: Some(note) }).await?;
        }
        let activity =
            Activity::record_change(member.id, message_id, Action::Changed, before, workout.id, summary).await?;

        Ok((workout.clone(), activity))
    })
    .await
}

/// The Exercise's sets, or one row with no reps that keeps it on the Workout until the Member gives them.
async fn add_rows(workout_id: i64, done: &Done, position: &mut i64) -> laravel::Result<()> {
    let rows: Vec<(Option<f64>, Option<i64>)> = match done.sets.as_slice() {
        [] => vec![(None, None)],
        sets => sets.iter().map(|set| (set.weight_kg, Some(set.reps))).collect(),
    };
    for (weight_kg, reps) in rows {
        *position += 1;
        create!(WorkoutSet {
            workout_id,
            exercise_id: done.exercise.id,
            position: *position,
            weight_kg,
            reps,
        })
        .await?;
    }

    Ok(())
}

/// Every Exercise on the Workout as it is now, grouped in the order done. An Exercise waiting for sets has none.
async fn card_exercises(workout: &Workout, done: &[Done]) -> laravel::Result<Vec<WorkoutCardExercise>> {
    let rows = WorkoutSet::query()
        .filter(WorkoutSet::workout_id.eq(workout.id))
        .order_by(WorkoutSet::position.asc())
        .order_by(WorkoutSet::id.asc())
        .get()
        .await?;

    let mut exercises: Vec<WorkoutCardExercise> = Vec::new();
    for row in rows {
        let set = row.reps.map(|reps| WorkoutCardSet {
            weight_kg: row.weight_kg,
            reps,
        });
        if let Some(exercise) = exercises
            .iter_mut()
            .find(|exercise| exercise.exercise_id == row.exercise_id)
        {
            exercise.sets.extend(set);
            continue;
        }
        let logged = done.iter().find(|done| done.exercise.id == row.exercise_id);
        let name = match logged {
            Some(done) => done.exercise.name.clone(),
            None => Exercise::find(row.exercise_id)
                .await?
                .map(|exercise| exercise.name)
                .unwrap_or_default(),
        };
        exercises.push(WorkoutCardExercise {
            exercise_id: row.exercise_id,
            name,
            new: logged.is_some_and(|done| done.new),
            sets: set.into_iter().collect(),
        });
    }

    Ok(exercises)
}

/// Matches the Planned Day's exercises to this Workout and to earlier Workouts on the same Day and Planned Day,
/// through the Member's Exercise names and aliases.
async fn progress(
    member: &User,
    planned_day: &DayOutline,
    workout: &Workout,
    logged: &[WorkoutCardExercise],
) -> laravel::Result<PlannedProgress> {
    let today = day::of(workout.performed_at, &member.time_zone)?;
    let mut earlier_ids = Vec::new();
    for earlier in Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .filter(Workout::planned_day_id.eq(planned_day.id))
        .filter(Workout::id.ne(workout.id))
        .filter(Workout::performed_at.gt(workout.performed_at.minus(2.days())))
        .get()
        .await?
    {
        if day::of(earlier.performed_at, &member.time_zone)? == today {
            earlier_ids.push(earlier.id);
        }
    }
    let mut done_ids: Vec<i64> = logged.iter().map(|exercise| exercise.exercise_id).collect();
    if !earlier_ids.is_empty() {
        let sets = WorkoutSet::query()
            .filter(WorkoutSet::workout_id.is_in(earlier_ids))
            .get()
            .await?;
        done_ids.extend(sets.into_iter().map(|set| set.exercise_id));
    }

    let mut remaining = Vec::new();
    for target in &planned_day.exercises {
        let exercise = Exercise::find_by_name(member.id, &target.name).await?;
        let done = exercise.is_some_and(|exercise| done_ids.contains(&exercise.id))
            || logged
                .iter()
                .any(|logged| logged.name.eq_ignore_ascii_case(target.name.trim()));
        if !done {
            remaining.push(target.clone());
        }
    }

    Ok(PlannedProgress {
        day_name: planned_day.name.clone(),
        done: planned_day.exercises.len() - remaining.len(),
        total: planned_day.exercises.len(),
        remaining,
    })
}

/// The main model's reply when it wrote one, else plain text in the Member's language; then how the Workout
/// stands against the Planned Day.
fn text(card: &WorkoutCard, said: Said, today: laravel::time::civil::Date) -> String {
    let vietnamese = said.vietnamese;
    let mut text = match said.reply {
        Some(reply) => reply,
        None => plain_text(card, vietnamese, today),
    };

    if let Some(planned) = &card.planned {
        text.push_str(&if vietnamese {
            format!(
                " Xong {}/{} bài của buổi {}.",
                planned.done, planned.total, planned.day_name
            )
        } else {
            format!(
                " That's {} of {} planned for {}.",
                planned.done, planned.total, planned.day_name
            )
        });
    }

    text
}

fn plain_text(card: &WorkoutCard, vietnamese: bool, today: laravel::time::civil::Date) -> String {
    let done: Vec<String> = card
        .exercises
        .iter()
        .filter(|exercise| !exercise.sets.is_empty())
        .map(|exercise| {
            if vietnamese {
                format!("{} hiệp {}", exercise.sets.len(), exercise.name)
            } else {
                format!("{} of {}", plural(exercise.sets.len(), "set"), exercise.name)
            }
        })
        .collect();
    let waiting: Vec<String> = card
        .exercises
        .iter()
        .filter(|exercise| exercise.sets.is_empty())
        .map(|exercise| exercise.name.clone())
        .collect();
    let new: Vec<String> = card
        .exercises
        .iter()
        .filter(|exercise| exercise.new)
        .map(|exercise| exercise.name.clone())
        .collect();

    let mut text = String::new();
    if !done.is_empty() {
        text.push_str(&if vietnamese {
            format!("Ngon lành! Đã ghi {}.", sentence(&done, "và"))
        } else {
            format!("Nice work! Logged {}.", sentence(&done, "and"))
        });
    }
    match (new.len(), vietnamese) {
        (0, _) => {}
        (1, false) => text.push_str(&format!(" {} is a new Exercise.", new[0])),
        (_, false) => text.push_str(&format!(" {} are new Exercises.", sentence(&new, "and"))),
        (_, true) => text.push_str(&format!(" Bài mới: {}.", sentence(&new, "và"))),
    }
    if !waiting.is_empty() {
        text.push_str(&if vietnamese {
            format!(
                " {} mấy kg, mấy rep, mấy hiệp? Gõ kiểu \"{} 60x10x3\" là được.",
                sentence(&waiting, "và"),
                waiting[0]
            )
        } else {
            format!(
                " How did {} go? Send the sets like \"{} 60x10x3\".",
                sentence(&waiting, "and"),
                waiting[0]
            )
        });
    }
    if card.day != today {
        text.push_str(&if vietnamese {
            format!(" Tính cho ngày {}.", card.day.strftime("%-d/%-m"))
        } else {
            format!(" It counts for {}.", day::label(card.day, today))
        });
    }

    text.trim().to_owned()
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// "a", "a and b", "a, b and c", with "và" for Vietnamese.
fn sentence(items: &[String], and: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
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

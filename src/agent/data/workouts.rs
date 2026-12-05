//! Workouts, their sets per Exercise, best sets, and the Training Plan the Member follows.

use std::collections::HashMap;

use laravel::time::civil;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MOST_LISTED, Range, arguments, range_parameters, round1};
use crate::ai::{Tool, ToolCall};
use crate::day;
use crate::models::{Exercise, PlannedDay, TrainingPlan, User, Workout, WorkoutSet, weekday_short};
use crate::progress::{TopSet, with_records};

const WORKOUTS: &str = "workouts";
const EXERCISE: &str = "exercise_history";
const PLAN: &str = "training_plan";

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: WORKOUTS.into(),
            description: "The Member's Workouts between two Days (inclusive), newest first: the Day, time, \
                the Planned Day it followed, and each Exercise with its sets (kg × reps; no kg means \
                bodyweight). Also how many Workouts and training Days. Leave out `from` or `to` to reach \
                back to the first Workout or up to today."
                .into(),
            parameters: range_parameters(json!({}), &[]),
        },
        Tool {
            name: EXERCISE.into(),
            description: "One Exercise's history between two Days: the top set of each session (heaviest, \
                then most reps), which sessions set a record, the best set in the range and the best set \
                ever. For questions like \"what's my best bench this month?\". When no Exercise matches, \
                the result lists the Member's Exercises so you can try again."
                .into(),
            parameters: range_parameters(
                json!({ "name": { "type": "string", "description": "The Exercise as the Member wrote it, like \"bench\"." } }),
                &["name"],
            ),
        },
        Tool {
            name: PLAN.into(),
            description: "The Training Plan the Member follows now: each Planned Day with its weekday and \
                target sets, reps and kg per Exercise."
                .into(),
            parameters: json!({ "type": "object", "properties": {} }),
        },
    ]
}

/// `None` when the call isn't a Workout tool.
pub async fn look_up(member: &User, call: &ToolCall) -> laravel::Result<Option<Value>> {
    let result = match call.name.as_str() {
        WORKOUTS => match arguments::<Range>(call) {
            Ok(range) => workouts(member, range).await?,
            Err(error) => error,
        },
        EXERCISE => match arguments::<Search>(call) {
            Ok(search) => exercise_history(member, search).await?,
            Err(error) => error,
        },
        PLAN => training_plan(member).await?,
        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[derive(Deserialize)]
struct Search {
    name: String,
    #[serde(flatten)]
    range: Range,
}

/// The Member's Workouts in the range, oldest first, each with its Day and sets.
async fn workouts_in(member: &User, range: &Range) -> laravel::Result<Vec<(Workout, civil::Date, Vec<WorkoutSet>)>> {
    let tz = &member.time_zone;
    let mut query = Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .order_by(Workout::performed_at.asc())
        .order_by(Workout::id.asc());
    if let Some(from) = range.from {
        query = query.filter(Workout::performed_at.ge(day::starts_at(from, tz)?));
    }
    if let Some(to) = range.to {
        query = query.filter(Workout::performed_at.lt(day::starts_at(to.tomorrow()?, tz)?));
    }
    let workouts = query.get().await?;

    let mut sets: HashMap<i64, Vec<WorkoutSet>> = HashMap::new();
    for set in WorkoutSet::query()
        .filter(WorkoutSet::workout_id.is_in(workouts.iter().map(|workout| workout.id).collect::<Vec<_>>()))
        .order_by(WorkoutSet::position.asc())
        .order_by(WorkoutSet::id.asc())
        .get()
        .await?
    {
        sets.entry(set.workout_id).or_default().push(set);
    }

    workouts
        .into_iter()
        .map(|workout| {
            let day = day::of(workout.performed_at, tz)?;
            let sets = sets.remove(&workout.id).unwrap_or_default();
            Ok((workout, day, sets))
        })
        .collect()
}

async fn workouts(member: &User, range: Range) -> laravel::Result<Value> {
    let workouts = workouts_in(member, &range).await?;
    if workouts.is_empty() {
        return Ok(json!({ "count": 0, "note": "No Workouts in this range." }));
    }
    let names: HashMap<i64, String> = Exercise::of(member.id)
        .await?
        .into_iter()
        .map(|exercise| (exercise.id, exercise.name))
        .collect();

    let mut training_days: Vec<civil::Date> = workouts.iter().map(|(_, day, _)| *day).collect();
    training_days.dedup();
    let mut listed = Vec::new();
    for (workout, day, sets) in workouts.iter().rev().take(MOST_LISTED) {
        let planned = match workout.planned_day_id {
            Some(id) => PlannedDay::find(id).await?.map(|planned| planned.name),
            None => None,
        };

        // Sets grouped by Exercise, in the order the Member did them.
        let mut exercises: Vec<(i64, Vec<Value>)> = Vec::new();
        for set in sets {
            let rows = match exercises.iter_mut().find(|(id, _)| *id == set.exercise_id) {
                Some((_, rows)) => rows,
                None => {
                    exercises.push((set.exercise_id, Vec::new()));
                    &mut exercises.last_mut().expect("just pushed").1
                }
            };
            if let Some(reps) = set.reps {
                rows.push(set_json(set.weight_kg, reps));
            }
        }

        listed.push(json!({
            "day": day.to_string(),
            "weekday": day.strftime("%A").to_string(),
            "time": day::clock(workout.performed_at, &member.time_zone)?,
            "planned_day": planned,
            "note": workout.note,
            "exercises": exercises
                .into_iter()
                .map(|(id, sets)| json!({
                    "name": names.get(&id).cloned().unwrap_or_default(),
                    "sets": if sets.is_empty() { json!("not given") } else { json!(sets) },
                }))
                .collect::<Vec<_>>(),
        }));
    }

    let mut result = json!({
        "count": workouts.len(),
        "training_days": training_days.len(),
        "workouts": listed,
    });
    if workouts.len() > MOST_LISTED {
        result["note"] = format!("Only the newest {MOST_LISTED} Workouts are listed.").into();
    }

    Ok(result)
}

/// The Member's Exercise by any name they use for it, then by part of its name when only one matches.
async fn find(member: &User, name: &str) -> laravel::Result<Result<Exercise, Value>> {
    if let Some(exercise) = Exercise::find_by_name(member.id, name).await? {
        return Ok(Ok(exercise));
    }

    let wanted = name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let exercises = Exercise::of(member.id).await?;
    let mut matching: Vec<&Exercise> = exercises
        .iter()
        .filter(|exercise| !wanted.is_empty() && exercise.name.to_lowercase().contains(&wanted))
        .collect();
    if matching.len() == 1 {
        return Ok(Ok(matching.remove(0).clone()));
    }

    let listed = if matching.is_empty() {
        exercises.iter().collect()
    } else {
        matching
    };
    Ok(Err(json!({
        "found": false,
        "note": if listed.is_empty() {
            "The Member hasn't logged any Exercises yet.".to_owned()
        } else {
            format!("No single Exercise is called \"{}\". Try again with one of these names.", name.trim())
        },
        "exercises": listed.iter().map(|exercise| exercise.name.as_str()).collect::<Vec<_>>(),
    })))
}

async fn exercise_history(member: &User, search: Search) -> laravel::Result<Value> {
    let exercise = match find(member, &search.name).await? {
        Ok(exercise) => exercise,
        Err(not_found) => return Ok(not_found),
    };

    // Records compare against every earlier session, so read the whole history and narrow it afterwards.
    let mut sessions = Vec::new();
    for (_, day, sets) in workouts_in(member, &Range { from: None, to: None }).await? {
        let top = sets
            .iter()
            .filter(|set| set.exercise_id == exercise.id)
            .filter_map(|set| {
                Some(TopSet {
                    day,
                    weight_kg: set.weight_kg,
                    reps: set.reps?,
                    record: false,
                })
            })
            .reduce(|top, set| if set.beats(&top) { set } else { top });
        let count = sets
            .iter()
            .filter(|set| set.exercise_id == exercise.id && set.reps.is_some())
            .count();
        if let Some(top) = top {
            sessions.push((top, count));
        }
    }
    let marked = with_records(sessions.iter().map(|(top, _)| *top).collect());
    let history: Vec<(TopSet, usize)> = marked
        .into_iter()
        .zip(sessions.iter().map(|(_, count)| *count))
        .collect();

    let best = |sessions: &[&(TopSet, usize)]| {
        sessions
            .iter()
            .map(|(top, _)| *top)
            .reduce(|best, set| if set.beats(&best) { set } else { best })
    };
    let in_range: Vec<&(TopSet, usize)> = history
        .iter()
        .filter(|(top, _)| search.range.from.is_none_or(|from| top.day >= from))
        .filter(|(top, _)| search.range.to.is_none_or(|to| top.day <= to))
        .collect();
    let best_ever = best(&history.iter().collect::<Vec<_>>());

    Ok(json!({
        "found": true,
        "exercise": exercise.name,
        "sessions_in_range": in_range.len(),
        "best_in_range": best(&in_range).map(top_json),
        "best_ever": best_ever.map(top_json),
        "sessions": in_range
            .iter()
            .rev()
            .take(MOST_LISTED)
            .map(|(top, sets)| {
                let mut row = top_json(*top);
                row["sets"] = (*sets).into();
                row["record"] = top.record.into();
                row
            })
            .collect::<Vec<_>>(),
    }))
}

async fn training_plan(member: &User) -> laravel::Result<Value> {
    let Some(plan) = TrainingPlan::current(member.id).await? else {
        return Ok(json!({ "found": false, "note": "The Member has no confirmed Training Plan." }));
    };

    Ok(json!({
        "found": true,
        "name": plan.name,
        "days": plan
            .days()
            .await?
            .into_iter()
            .map(|day| json!({
                "weekday": weekday_short(day.weekday),
                "name": day.name,
                "exercises": day
                    .exercises
                    .into_iter()
                    .map(|exercise| json!({
                        "name": exercise.name,
                        "sets": exercise.sets,
                        "reps": exercise.reps,
                        "kg": exercise.weight_kg.map(round1),
                    }))
                    .collect::<Vec<_>>(),
            }))
            .collect::<Vec<_>>(),
    }))
}

fn top_json(top: TopSet) -> Value {
    let mut row = set_json(top.weight_kg, top.reps);
    row["day"] = top.day.to_string().into();
    row
}

fn set_json(weight_kg: Option<f64>, reps: i64) -> Value {
    match weight_kg {
        Some(kg) => json!({ "kg": round1(kg), "reps": reps }),
        None => json!({ "kg": null, "bodyweight": true, "reps": reps }),
    }
}

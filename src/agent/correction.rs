//! Corrections in plain words ("that last set was 6 not 7", "delete the curls"): the main model picks the change
//! from the Member's recent Entries, and anything that removes an Entry or part of one passes a second decision
//! check against what the Member actually asked before it runs.

use std::collections::BTreeSet;

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use serde::Deserialize;
use serde_json::json;

use super::{CONFIDENT, Failure, Reply};
use crate::ai::{self, AiClient, Decision, Generation, Tool, ToolCall};
use crate::day;
use crate::models::{
    Action, Activity, AiConnection, AiUsage, Exercise, FoodItem, Meal, Message, Purpose, Snapshot, Subject, User,
    WeighIn, Workout, WorkoutSet,
};
use crate::today::Today;

/// How many of each kind of Entry the model sees.
const MOST_RECENT: u64 = 8;

const EDITOR: &str = "You correct logs in a gym tracker. The Member tells you, in their own words, what is wrong \
with something they logged. Their recent logs are listed below with ids, newest first; \"last\" or \"that\" means \
the newest one that fits. Call the tool that makes exactly the change they asked for, and nothing else. Remove only \
what they ask to remove. When they say something happened at another time or on another Day, move it with \
change_time. If you can't tell which log they mean, reply with one short question instead of calling \
a tool.";

/// Reads the correction, checks anything destructive, applies it and records each change as an Activity item.
pub async fn correct(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
) -> Result<Reply, Failure> {
    let recent = Recent::of(member).await?;
    if recent.is_empty() {
        return Ok(Reply::new("There's nothing from the last 30 days to change yet."));
    }

    let generation = Generation {
        system: format!("{EDITOR}\n\n{}", recent.describe(member)?),
        messages: vec![ai::Message::user(&subject.text)],
        tools: tools(),
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    spent(connection, subject, main_model, generated.usage).await?;

    let changes: Vec<Change> = generated
        .tool_calls
        .iter()
        .filter_map(|call| Change::read(call, &recent))
        .collect();
    if changes.is_empty() {
        let question = generated.text.trim();
        return Ok(Reply::new(if question.is_empty() {
            "Which log should I change? Tell me what it was and what's wrong with it."
        } else {
            question
        }));
    }

    let mut done = Vec::new();
    let mut held_back = Vec::new();
    let mut meal_days = BTreeSet::new();
    for change in changes {
        let description = change.describe(&recent).await?;
        if change.removes() && !asked_for(ai, connection, subject, &description).await? {
            held_back.push(description);
            continue;
        }
        if let Some(day) = change.meal_day(&recent) {
            meal_days.insert(day);
        }
        let summary = past(&description);
        apply(member, subject.id, &change, &summary).await?;
        done.push(summary);
    }

    let mut text = String::new();
    if !done.is_empty() {
        text.push_str(&format!("Done: {}.", lowercase_first(&sentence(&done))));
        text.push_str(" You can undo it from Activity.");
    }
    if !held_back.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&format!(
            "I didn't {}, because I'm not sure that's what you asked. Tell me exactly what to remove.",
            lowercase_first(&sentence(&held_back))
        ));
    }

    let mut reply = Reply::new(text);
    for day in meal_days {
        reply = reply.card(super::meal::today_card(&Today::on(member, day).await?));
    }

    Ok(reply)
}

/// The gate: a second decision on whether the Member asked for this removal, before anything is deleted.
pub(super) async fn asked_for(
    ai: &dyn AiClient,
    connection: &AiConnection,
    subject: &Message,
    description: &str,
) -> Result<bool, Failure> {
    let decision = Decision::new("Did the Member ask for this change?")
        .context(&format!(
            "The Member wrote: \"{}\"\nThe app is about to: {description}",
            subject.text
        ))
        .option("asked", "The Member asked for exactly this, in their own words.")
        .option(
            "not_asked",
            "The Member did not ask for this, asked for something else, or only part of it.",
        );
    let decision_model = connection.decision_model.as_deref().unwrap_or_default();
    let main_model = connection.main_model.as_deref().unwrap_or_default();

    let mut tries = vec![(connection.decision_credentials(), decision_model)];
    if main_model != decision_model {
        tries.push((connection.credentials(), main_model));
    }
    for (credentials, model) in tries {
        let decided = ai.decide(&credentials, model, &decision).await?;
        if let Some(decided) = &decided {
            spent(connection, subject, model, decided.usage).await?;
        }
        if let Some(decided) = decided.filter(|decided| decided.confidence() >= CONFIDENT) {
            return Ok(decided.choice == "asked");
        }
    }

    Ok(false)
}

async fn spent(connection: &AiConnection, message: &Message, model: &str, usage: ai::Usage) -> laravel::Result<()> {
    AiUsage::record(
        message.user_id,
        Some(message.id),
        connection.provider,
        model,
        Purpose::Message,
        usage,
    )
    .await
}

/// The Member's Entries from the last [`day::MOST_DAYS_BACK`] Days that a correction may touch.
struct Recent {
    today: civil::Date,
    time_zone: String,
    meals: Vec<(Meal, Vec<FoodItem>)>,
    workouts: Vec<(Workout, Vec<WorkoutSet>)>,
    weigh_ins: Vec<WeighIn>,
    exercises: Vec<Exercise>,
}

impl Recent {
    async fn of(member: &User) -> laravel::Result<Self> {
        let now = laravel::now().timestamp();
        let today = day::of(now, &member.time_zone)?;
        let since = now.minus((day::MOST_DAYS_BACK + 1).days());

        let mut meals = Vec::new();
        for meal in Meal::query()
            .filter(Meal::user_id.eq(member.id))
            .filter(Meal::eaten_at.gt(since))
            .order_by(Meal::eaten_at.desc())
            .limit(MOST_RECENT)
            .get()
            .await?
        {
            let items = meal.items().await?;
            meals.push((meal, items));
        }

        let mut workouts = Vec::new();
        for workout in Workout::query()
            .filter(Workout::user_id.eq(member.id))
            .filter(Workout::performed_at.gt(since))
            .order_by(Workout::performed_at.desc())
            .limit(MOST_RECENT)
            .get()
            .await?
        {
            let sets = WorkoutSet::query()
                .filter(WorkoutSet::workout_id.eq(workout.id))
                .order_by(WorkoutSet::position.asc())
                .get()
                .await?;
            workouts.push((workout, sets));
        }

        let weigh_ins = WeighIn::query()
            .filter(WeighIn::user_id.eq(member.id))
            .filter(WeighIn::weighed_at.gt(since))
            .order_by(WeighIn::weighed_at.desc())
            .limit(MOST_RECENT)
            .get()
            .await?;

        Ok(Self {
            today,
            time_zone: member.time_zone.clone(),
            meals,
            workouts,
            weigh_ins,
            exercises: Exercise::of(member.id).await?,
        })
    }

    fn is_empty(&self) -> bool {
        self.meals.is_empty() && self.workouts.is_empty() && self.weigh_ins.is_empty()
    }

    fn exercise_name(&self, exercise_id: i64) -> &str {
        self.exercises
            .iter()
            .find(|exercise| exercise.id == exercise_id)
            .map_or("an exercise", |exercise| exercise.name.as_str())
    }

    fn meal(&self, id: i64) -> Option<&(Meal, Vec<FoodItem>)> {
        self.meals.iter().find(|(meal, _)| meal.id == id)
    }

    fn meal_of_item(&self, item_id: i64) -> Option<(&Meal, &FoodItem)> {
        self.meals
            .iter()
            .find_map(|(meal, items)| items.iter().find(|item| item.id == item_id).map(|item| (meal, item)))
    }

    fn workout(&self, id: i64) -> Option<&(Workout, Vec<WorkoutSet>)> {
        self.workouts.iter().find(|(workout, _)| workout.id == id)
    }

    fn workout_of_set(&self, set_id: i64) -> Option<(&Workout, &WorkoutSet)> {
        self.workouts
            .iter()
            .find_map(|(workout, sets)| sets.iter().find(|set| set.id == set_id).map(|set| (workout, set)))
    }

    /// The logs as the model reads them, with the ids the tools take.
    fn describe(&self, member: &User) -> laravel::Result<String> {
        let mut text = format!("Today is {}.\n\nRecent logs:", self.today.strftime("%A %-d %B %Y"));
        let when = |at| -> laravel::Result<String> {
            let day = day::of(at, &member.time_zone)?;
            Ok(format!(
                "{} {}",
                day::label(day, self.today),
                day::clock(at, &member.time_zone)?
            ))
        };

        for (meal, items) in &self.meals {
            text.push_str(&format!(
                "\nMeal {} · {} · {}",
                meal.id,
                slot_name(meal),
                when(meal.eaten_at)?
            ));
            for item in items {
                text.push_str(&format!(
                    "\n  food item {}: {}, {}, {} kcal, {} g protein",
                    item.id, item.name, item.amount, item.calories, item.protein_g
                ));
            }
        }
        for (workout, sets) in &self.workouts {
            text.push_str(&format!("\nWorkout {} · {}", workout.id, when(workout.performed_at)?));
            for set in sets {
                text.push_str(&format!(
                    "\n  set {}: {} {}",
                    set.id,
                    self.exercise_name(set.exercise_id),
                    set_text(set.weight_kg, set.reps)
                ));
            }
        }
        for weigh_in in &self.weigh_ins {
            text.push_str(&format!(
                "\nWeigh-in {} · {} · {} kg",
                weigh_in.id,
                when(weigh_in.weighed_at)?,
                weigh_in.weight_kg
            ));
        }

        Ok(text)
    }
}

/// One change a tool call asks for, checked against the Member's own recent Entries.
enum Change {
    WeighIn {
        id: i64,
        weight_kg: f64,
    },
    FoodItem {
        id: i64,
        edit: FoodEdit,
    },
    Set {
        id: i64,
        weight_kg: Option<f64>,
        reps: Option<i64>,
    },
    RemoveFoodItems {
        meal_id: i64,
        ids: Vec<i64>,
    },
    RemoveSets {
        workout_id: i64,
        ids: Vec<i64>,
    },
    RemoveMeal(i64),
    RemoveWorkout(i64),
    RemoveWeighIn(i64),
    Time {
        subject: Subject,
        id: i64,
        at: Timestamp,
    },
}

#[derive(Default, Deserialize)]
struct FoodEdit {
    name: Option<String>,
    amount: Option<String>,
    calories: Option<f64>,
    protein_g: Option<f64>,
}

impl Change {
    fn read(call: &ToolCall, recent: &Recent) -> Option<Self> {
        let arguments = &call.arguments;
        let id = |key: &str| arguments[key].as_i64();
        let ids = |key: &str| -> Vec<i64> {
            arguments[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_i64)
                .collect()
        };

        match call.name.as_str() {
            "change_weigh_in" => {
                let weigh_in = recent.weigh_ins.iter().find(|w| Some(w.id) == id("weigh_in_id"))?;
                let weight_kg = arguments["weight_kg"]
                    .as_f64()
                    .filter(|kg| (30.0..=250.0).contains(kg))?;
                Some(Change::WeighIn {
                    id: weigh_in.id,
                    weight_kg,
                })
            }
            "change_food_item" => {
                let (_, item) = recent.meal_of_item(id("food_item_id")?)?;
                let edit: FoodEdit = serde_json::from_value(arguments.clone()).ok()?;
                Some(Change::FoodItem { id: item.id, edit })
            }
            "change_set" => {
                let (_, set) = recent.workout_of_set(id("set_id")?)?;
                let weight_kg = arguments["weight_kg"].as_f64().filter(|kg| (0.0..=500.0).contains(kg));
                let reps = arguments["reps"].as_i64().filter(|reps| (1..=100).contains(reps));
                (weight_kg.is_some() || reps.is_some()).then_some(Change::Set {
                    id: set.id,
                    weight_kg,
                    reps,
                })
            }
            "remove_food_items" => {
                let ids = ids("food_item_ids");
                let (meal, _) = recent.meal_of_item(*ids.first()?)?;
                let ids = ids
                    .into_iter()
                    .filter(|id| recent.meal_of_item(*id).is_some_and(|(of, _)| of.id == meal.id))
                    .collect();
                Some(Change::RemoveFoodItems { meal_id: meal.id, ids })
            }
            "remove_sets" => {
                let ids = ids("set_ids");
                let (workout, _) = recent.workout_of_set(*ids.first()?)?;
                let ids = ids
                    .into_iter()
                    .filter(|id| recent.workout_of_set(*id).is_some_and(|(of, _)| of.id == workout.id))
                    .collect();
                Some(Change::RemoveSets {
                    workout_id: workout.id,
                    ids,
                })
            }
            "change_time" => {
                let entry_id = id("id")?;
                let subject = match arguments["entry"].as_str()? {
                    "meal" if recent.meal(entry_id).is_some() => Subject::Meal,
                    "workout" if recent.workout(entry_id).is_some() => Subject::Workout,
                    "weigh_in" if recent.weigh_ins.iter().any(|w| w.id == entry_id) => Subject::WeighIn,
                    _ => return None,
                };
                let when = day::When::days_back(arguments["days_ago"].as_i64().unwrap_or_default())
                    .at_clock(day::clock_in(arguments["time"].as_str()?));
                let at = when.moment(laravel::now().timestamp(), &recent.time_zone).ok()??;
                Some(Change::Time {
                    subject,
                    id: entry_id,
                    at,
                })
            }
            "remove_entry" => {
                let entry_id = id("id")?;
                match arguments["entry"].as_str()? {
                    "meal" => recent.meal(entry_id).map(|_| Change::RemoveMeal(entry_id)),
                    "workout" => recent.workout(entry_id).map(|_| Change::RemoveWorkout(entry_id)),
                    "weigh_in" => recent
                        .weigh_ins
                        .iter()
                        .any(|w| w.id == entry_id)
                        .then_some(Change::RemoveWeighIn(entry_id)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn removes(&self) -> bool {
        matches!(
            self,
            Change::RemoveFoodItems { .. }
                | Change::RemoveSets { .. }
                | Change::RemoveMeal(_)
                | Change::RemoveWorkout(_)
                | Change::RemoveWeighIn(_)
        )
    }

    /// The Day whose totals move, when the change touches a Meal.
    fn meal_day(&self, recent: &Recent) -> Option<civil::Date> {
        let meal_id = match self {
            Change::FoodItem { id, .. } => recent.meal_of_item(*id)?.0.id,
            Change::RemoveFoodItems { meal_id, .. } => *meal_id,
            Change::RemoveMeal(id) => *id,
            Change::Time {
                subject: Subject::Meal,
                id,
                ..
            } => *id,
            _ => return None,
        };

        recent.meal(meal_id).map(|(meal, _)| meal.day)
    }

    /// What the change will do, in words, for the gate and the reply: "Remove the curls from the Workout".
    async fn describe(&self, recent: &Recent) -> laravel::Result<String> {
        Ok(match self {
            Change::WeighIn { id, weight_kg } => {
                let was = recent
                    .weigh_ins
                    .iter()
                    .find(|w| w.id == *id)
                    .map_or(0.0, |w| w.weight_kg);
                format!("Change Weigh-in to {weight_kg} kg (was {was} kg)")
            }
            Change::FoodItem { id, edit } => {
                let Some((meal, item)) = recent.meal_of_item(*id) else {
                    return Ok(String::new());
                };
                let calories = edit.calories.map_or(item.calories, |kcal| kcal.round() as i64);
                let protein = edit.protein_g.unwrap_or(item.protein_g);
                format!(
                    "Change {} in {} to {}, {calories} kcal, {protein} g protein",
                    edit.name.as_deref().unwrap_or(&item.name),
                    slot_name(meal).to_lowercase(),
                    edit.amount.as_deref().unwrap_or(&item.amount),
                )
            }
            Change::Set { id, weight_kg, reps } => {
                let Some((_, set)) = recent.workout_of_set(*id) else {
                    return Ok(String::new());
                };
                format!(
                    "Change a {} set to {} (was {})",
                    recent.exercise_name(set.exercise_id),
                    set_text(weight_kg.or(set.weight_kg), reps.or(set.reps)),
                    set_text(set.weight_kg, set.reps)
                )
            }
            Change::RemoveFoodItems { meal_id, ids } => {
                let Some((meal, items)) = recent.meal(*meal_id) else {
                    return Ok(String::new());
                };
                let names: Vec<String> = items
                    .iter()
                    .filter(|item| ids.contains(&item.id))
                    .map(|item| item.name.clone())
                    .collect();
                format!("Remove {} from {}", sentence(&names), slot_name(meal).to_lowercase())
            }
            Change::RemoveSets { workout_id, ids } => {
                let Some((_, sets)) = recent.workout(*workout_id) else {
                    return Ok(String::new());
                };
                let mut counts: Vec<(i64, usize)> = Vec::new();
                for set in sets.iter().filter(|set| ids.contains(&set.id)) {
                    match counts.iter_mut().find(|(exercise, _)| *exercise == set.exercise_id) {
                        Some((_, count)) => *count += 1,
                        None => counts.push((set.exercise_id, 1)),
                    }
                }
                let parts: Vec<String> = counts
                    .into_iter()
                    .map(|(exercise, count)| format!("{} ({})", recent.exercise_name(exercise), plural(count, "set")))
                    .collect();
                format!("Remove {} from the Workout", sentence(&parts))
            }
            Change::RemoveMeal(id) => {
                let Some((meal, items)) = recent.meal(*id) else {
                    return Ok(String::new());
                };
                let names: Vec<String> = items.iter().map(|item| item.name.clone()).collect();
                format!("Remove {}: {}", slot_name(meal).to_lowercase(), names.join(", "))
            }
            Change::RemoveWorkout(id) => {
                let Some((_, sets)) = recent.workout(*id) else {
                    return Ok(String::new());
                };
                let mut names: Vec<String> = Vec::new();
                for set in sets {
                    let name = recent.exercise_name(set.exercise_id).to_owned();
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                format!("Remove the Workout: {}", names.join(", "))
            }
            Change::RemoveWeighIn(id) => {
                let kg = recent
                    .weigh_ins
                    .iter()
                    .find(|w| w.id == *id)
                    .map_or(0.0, |w| w.weight_kg);
                format!("Remove the {kg} kg Weigh-in")
            }
            Change::Time { subject, id, at } => {
                let what = match subject {
                    Subject::Meal => recent
                        .meal(*id)
                        .map_or("the Meal".to_owned(), |(meal, _)| slot_name(meal).to_lowercase()),
                    Subject::Workout => "the Workout".to_owned(),
                    _ => "the Weigh-in".to_owned(),
                };
                let on = day::of(*at, &recent.time_zone)?;
                format!(
                    "Move {what} to {} {}",
                    day::label(on, recent.today),
                    day::clock(*at, &recent.time_zone)?
                )
            }
        })
    }
}

/// Makes the change and records it, with the Entry as it was, in one transaction.
async fn apply(member: &User, message_id: i64, change: &Change, summary: &str) -> laravel::Result<()> {
    let summary = summary.to_owned();

    db::transaction(async |_tx| {
        match change {
            Change::WeighIn { id, weight_kg } => {
                let mut weigh_in = WeighIn::find_or_fail(*id).await?;
                let before = Snapshot::of_weigh_in(&weigh_in);
                update!(weigh_in { weight_kg: *weight_kg }).await?;
                Activity::record_change(member.id, message_id, Action::Changed, before, *id, summary).await?;
            }
            Change::FoodItem { id, edit } => {
                let mut item = FoodItem::find_or_fail(*id).await?;
                let meal = Meal::find_or_fail(item.meal_id).await?;
                let before = Snapshot::of_meal(&meal).await?;
                let name = edit
                    .name
                    .as_deref()
                    .map_or(item.name.clone(), |name| name.trim().to_owned());
                let amount = edit
                    .amount
                    .as_deref()
                    .map_or(item.amount.clone(), |amount| amount.trim().to_owned());
                let calories = edit.calories.map_or(item.calories, |kcal| kcal.max(0.0).round() as i64);
                let protein_g = edit
                    .protein_g
                    .map_or(item.protein_g, |protein| (protein.max(0.0) * 10.0).round() / 10.0);
                update!(item {
                    name,
                    amount,
                    calories,
                    protein_g
                })
                .await?;
                Activity::record_change(member.id, message_id, Action::Changed, before, meal.id, summary).await?;
            }
            Change::Set { id, weight_kg, reps } => {
                let mut set = WorkoutSet::find_or_fail(*id).await?;
                let workout = Workout::find_or_fail(set.workout_id).await?;
                let before = Snapshot::of_workout(&workout).await?;
                let weight_kg = weight_kg.or(set.weight_kg);
                let reps = reps.or(set.reps);
                update!(set { weight_kg, reps }).await?;
                Activity::record_change(member.id, message_id, Action::Changed, before, workout.id, summary).await?;
            }
            Change::RemoveFoodItems { meal_id, ids } => {
                let meal = Meal::find_or_fail(*meal_id).await?;
                let before = Snapshot::of_meal(&meal).await?;
                FoodItem::query()
                    .filter(FoodItem::meal_id.eq(meal.id))
                    .filter(FoodItem::id.is_in(ids.clone()))
                    .delete()
                    .await?;
                let action = if meal.items().await?.is_empty() {
                    Meal::query().filter(Meal::id.eq(meal.id)).delete().await?;
                    Action::Removed
                } else {
                    Action::Changed
                };
                Activity::record_change(member.id, message_id, action, before, meal.id, summary).await?;
            }
            Change::RemoveSets { workout_id, ids } => {
                let workout = Workout::find_or_fail(*workout_id).await?;
                let before = Snapshot::of_workout(&workout).await?;
                WorkoutSet::query()
                    .filter(WorkoutSet::workout_id.eq(workout.id))
                    .filter(WorkoutSet::id.is_in(ids.clone()))
                    .delete()
                    .await?;
                let left = WorkoutSet::query()
                    .filter(WorkoutSet::workout_id.eq(workout.id))
                    .count()
                    .await?;
                let action = if left == 0 {
                    Workout::query().filter(Workout::id.eq(workout.id)).delete().await?;
                    Action::Removed
                } else {
                    Action::Changed
                };
                Activity::record_change(member.id, message_id, action, before, workout.id, summary).await?;
            }
            Change::RemoveMeal(id) => {
                let meal = Meal::find_or_fail(*id).await?;
                let before = Snapshot::of_meal(&meal).await?;
                Meal::query().filter(Meal::id.eq(meal.id)).delete().await?;
                Activity::record_change(member.id, message_id, Action::Removed, before, meal.id, summary).await?;
            }
            Change::RemoveWorkout(id) => {
                let workout = Workout::find_or_fail(*id).await?;
                let before = Snapshot::of_workout(&workout).await?;
                Workout::query().filter(Workout::id.eq(workout.id)).delete().await?;
                Activity::record_change(member.id, message_id, Action::Removed, before, workout.id, summary).await?;
            }
            Change::RemoveWeighIn(id) => {
                let weigh_in = WeighIn::find_or_fail(*id).await?;
                let before = Snapshot::of_weigh_in(&weigh_in);
                WeighIn::query().filter(WeighIn::id.eq(weigh_in.id)).delete().await?;
                Activity::record_change(member.id, message_id, Action::Removed, before, weigh_in.id, summary).await?;
            }
            Change::Time { subject, id, at } => {
                crate::entries::move_to(member, *subject, *id, *at, Some(message_id)).await?;
            }
        }

        Ok(())
    })
    .await
}

/// "Remove the curls" as "Removed the curls", for the Activity item and the reply.
fn past(description: &str) -> String {
    if let Some(rest) = description.strip_prefix("Remove ") {
        format!("Removed {rest}")
    } else if let Some(rest) = description.strip_prefix("Move ") {
        format!("Moved {rest}")
    } else if let Some(rest) = description.strip_prefix("Change ") {
        format!("Changed {rest}")
    } else {
        description.to_owned()
    }
}

fn slot_name(meal: &Meal) -> &'static str {
    match meal.slot {
        crate::models::Slot::Breakfast => "Breakfast",
        crate::models::Slot::Lunch => "Lunch",
        crate::models::Slot::Dinner => "Dinner",
        crate::models::Slot::Snack => "Snack",
    }
}

fn set_text(weight_kg: Option<f64>, reps: Option<i64>) -> String {
    match (weight_kg, reps) {
        (_, None) => "sets not given yet".into(),
        (Some(kg), Some(reps)) => format!("{kg} kg × {reps}"),
        (None, Some(reps)) => format!("bodyweight × {reps}"),
    }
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

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "change_weigh_in".into(),
            description: "Change the weight of one Weigh-in.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "weigh_in_id": { "type": "integer" },
                    "weight_kg": { "type": "number" }
                },
                "required": ["weigh_in_id", "weight_kg"]
            }),
        },
        Tool {
            name: "change_food_item".into(),
            description: "Change one food item of a Meal. Give only what changes; when the amount changes, give \
                          the calories and protein for the new amount too."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "food_item_id": { "type": "integer" },
                    "name": { "type": "string" },
                    "amount": { "type": "string" },
                    "calories": { "type": "number" },
                    "protein_g": { "type": "number" }
                },
                "required": ["food_item_id"]
            }),
        },
        Tool {
            name: "change_set".into(),
            description: "Change the weight or reps of one set. Give only what changes.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "set_id": { "type": "integer" },
                    "weight_kg": { "type": "number" },
                    "reps": { "type": "integer" }
                },
                "required": ["set_id"]
            }),
        },
        Tool {
            name: "remove_food_items".into(),
            description: "Remove food items from one Meal.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "food_item_ids": { "type": "array", "items": { "type": "integer" } }
                },
                "required": ["food_item_ids"]
            }),
        },
        Tool {
            name: "remove_sets".into(),
            description: "Remove sets from one Workout, such as every set of one exercise.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "set_ids": { "type": "array", "items": { "type": "integer" } }
                },
                "required": ["set_ids"]
            }),
        },
        Tool {
            name: "change_time".into(),
            description: "Move a whole Meal, Workout or Weigh-in to another time, or another Day.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "entry": { "type": "string", "enum": ["meal", "workout", "weigh_in"] },
                    "id": { "type": "integer" },
                    "days_ago": { "type": "integer", "description": "The Day it moves to: 0 for today, 1 for yesterday, and so on." },
                    "time": { "type": "string", "description": "The new time of day, as HH:MM in 24 hours." }
                },
                "required": ["entry", "id", "days_ago", "time"]
            }),
        },
        Tool {
            name: "remove_entry".into(),
            description: "Remove a whole Meal, Workout or Weigh-in.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "entry": { "type": "string", "enum": ["meal", "workout", "weigh_in"] },
                    "id": { "type": "integer" }
                },
                "required": ["entry", "id"]
            }),
        },
    ]
}

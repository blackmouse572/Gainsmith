pub mod merge;

use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::day;
use crate::models::{Exercise, User, Workout, WorkoutSet};

#[derive(Serialize)]
struct ExerciseRow {
    id: i64,
    name: String,
    aliases: Vec<String>,
    sets: usize,
    last_day: Option<String>,
}

/// The Member's Exercises with every way they write them, so they can rename and merge them.
pub async fn index(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Exercises"));

    let exercises = Exercise::of(member.id).await?;
    let sets = WorkoutSet::query()
        .filter(WorkoutSet::exercise_id.is_in(exercises.keys()))
        .get()
        .await?;
    let performed_at: HashMap<i64, _> = Workout::query()
        .filter(Workout::user_id.eq(member.id))
        .get()
        .await?
        .into_iter()
        .map(|workout| (workout.id, workout.performed_at))
        .collect();

    let mut rows = Vec::with_capacity(exercises.len());
    for exercise in exercises {
        let done: Vec<&WorkoutSet> = sets.iter().filter(|set| set.exercise_id == exercise.id).collect();
        let last = done.iter().filter_map(|set| performed_at.get(&set.workout_id)).max();
        rows.push(ExerciseRow {
            id: exercise.id,
            aliases: exercise.aliases().await?,
            name: exercise.name,
            sets: done.iter().filter(|set| set.reps.is_some()).count(),
            last_day: last
                .map(|at| day::of(*at, &member.time_zone))
                .transpose()?
                .map(|day| day.to_string()),
        });
    }

    Ok(inertia::render("Exercises", props! { exercises => rows }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RenameExercise {
    #[validate(required, max_length(60))]
    name: String,
}

/// Renames the Exercise. The new name is also an alias, and the old ones keep working.
pub async fn update(
    member: Authenticated<User>,
    mut exercise: Exercise,
    Valid(form): Valid<RenameExercise>,
) -> laravel::Result<Redirect> {
    if exercise.user_id != member.id {
        laravel::abort!(404);
    }
    let name = form.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(other) = Exercise::find_by_name(member.id, &name).await?
        && other.id != exercise.id
    {
        invalid!(name => format!("You already have {}. Merge them instead.", other.name));
    }

    exercise.add_alias(&name).await?;
    update!(exercise { name }).await?;

    Ok(Redirect::back())
}

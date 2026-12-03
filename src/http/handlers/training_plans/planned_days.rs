use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::training_plans::draft_of;
use crate::models::{ExerciseTarget, PlannedDay, TrainingPlan, User};

/// The Member's corrections to one day of a plan they are checking.
#[laravel::input]
#[validate(authenticated)]
pub struct DayRevision {
    #[validate(required, max_length(80), label = "day name")]
    pub name: String,
    #[validate(required, min_items(1), max_items(20))]
    pub exercises: Vec<ExerciseRevision>,
}

#[laravel::input]
pub struct ExerciseRevision {
    #[validate(required, max_length(80), label = "exercise")]
    pub name: String,
    #[validate(required, between(1, 20).message("1 to 20 sets."))]
    pub sets: i64,
    #[validate(required, between(1, 100).message("1 to 100 reps."))]
    pub reps: i64,
    #[validate(between(0.5, 500.0).message("Leave it empty for bodyweight."), label = "weight")]
    pub weight_kg: Option<f64>,
}

/// Edit on a Planned Day before the plan is saved.
pub async fn update(
    member: Authenticated<User>,
    day: PlannedDay,
    Valid(revision): Valid<DayRevision>,
) -> laravel::Result<Redirect> {
    draft_of(&member, TrainingPlan::find_or_fail(day.training_plan_id).await?)?;
    let exercises: Vec<ExerciseTarget> = revision
        .exercises
        .into_iter()
        .map(|exercise| ExerciseTarget {
            name: exercise.name.trim().to_owned(),
            sets: exercise.sets,
            reps: exercise.reps,
            weight_kg: exercise.weight_kg,
        })
        .collect();
    day.revise(revision.name.trim().to_owned(), &exercises).await?;

    Ok(Redirect::back())
}

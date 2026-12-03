use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::training_plans::draft_of;
use crate::models::{TrainingPlan, User};

/// Confirm on a Plan Card: the draft replaces the current plan, which is kept for the Workouts that followed it.
pub async fn store(member: Authenticated<User>, plan: TrainingPlan) -> laravel::Result<Redirect> {
    draft_of(&member, plan)?.confirm().await?;

    Ok(Redirect::back())
}

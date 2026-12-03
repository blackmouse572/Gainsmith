pub mod ai_connection;
pub mod body_stats;
pub mod daily_target;
pub mod food_preferences;
pub mod pt_target;
pub mod target_adjustment;
pub mod training_plan;
pub mod training_plan_confirmation;

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::thread;
use crate::models::User;
use crate::onboarding;

/// Sends the Member to the first step they haven't finished, or to the Thread when there is none.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Redirect> {
    Ok(match onboarding::next_step(member.id).await? {
        Some(step) => Redirect::to(step.path()),
        None => redirect!(thread::show),
    })
}

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::onboarding;
use crate::models::{TrainingPlan, User};
use crate::onboarding::Step;

/// Save plan: the draft the Member checked becomes their Planned Days, then Onboarding moves on.
pub async fn store(member: Authenticated<User>) -> laravel::Result<Redirect> {
    let Some(draft) = TrainingPlan::draft_of(member.id).await? else {
        return Ok(Redirect::to(Step::TrainingPlan.path()));
    };
    draft.confirm().await?;

    onboarding::show(member).await
}

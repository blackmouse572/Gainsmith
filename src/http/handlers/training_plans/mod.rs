pub mod confirmation;
pub mod planned_days;

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{TrainingPlan, User};

/// Cancel on a Plan Card: the draft goes and the current plan stays.
pub async fn destroy(member: Authenticated<User>, plan: TrainingPlan) -> laravel::Result<Redirect> {
    let plan = draft_of(&member, plan)?;
    TrainingPlan::query()
        .filter(TrainingPlan::id.eq(plan.id))
        .delete()
        .await?;

    Ok(Redirect::back())
}

/// The Member's own plan that is still a draft; a saved plan can only be replaced by a new one.
pub fn draft_of(member: &User, plan: TrainingPlan) -> laravel::Result<TrainingPlan> {
    if plan.user_id != member.id {
        laravel::abort!(404);
    }
    if !plan.is_draft() {
        laravel::abort!(409);
    }

    Ok(plan)
}

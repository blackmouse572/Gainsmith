use laravel::auth::Authenticated;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;
use crate::onboarding;

/// Keeps the Thread and the rest of the app locked until every required Onboarding step is done.
#[middleware]
pub async fn ensure_onboarded(member: Authenticated<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(step) = onboarding::next_step(member.id).await? {
        return Ok(Redirect::to(step.path()).into_response());
    }

    Ok(next.run(request).await)
}

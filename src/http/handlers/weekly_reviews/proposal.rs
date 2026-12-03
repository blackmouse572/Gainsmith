use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{User, WeeklyReview};
use crate::weekly_review;

/// Apply on a Weekly Review Card: its proposed calories become the Daily Target.
pub async fn update(member: Authenticated<User>, review: WeeklyReview) -> laravel::Result<Redirect> {
    if review.user_id != member.id {
        laravel::abort!(404);
    }
    weekly_review::apply(&member, review).await?;

    Ok(Redirect::back())
}

/// Keep as is on a Weekly Review Card: the proposal is declined.
pub async fn destroy(member: Authenticated<User>, review: WeeklyReview) -> laravel::Result<Redirect> {
    if review.user_id != member.id {
        laravel::abort!(404);
    }
    weekly_review::keep(review).await?;

    Ok(Redirect::back())
}

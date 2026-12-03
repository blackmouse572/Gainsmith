use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{User, WeeklyReview, WeeklyReviewCard};
use crate::progress::{Progress, Range};
use crate::weekly_review;

#[laravel::query]
pub struct ProgressFilters {
    range: Option<Range>,
}

/// The weight trend, eating against the Daily Target, strength per Exercise and past Weekly Reviews.
pub async fn show(member: Authenticated<User>, Query(filters): Query<ProgressFilters>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Progress"));

    let progress = Progress::of(&member, filters.range.unwrap_or_default()).await?;
    let reviews = WeeklyReview::of(member.id).await?;
    let mut cards = weekly_review::cards_of(member.id, &reviews).await?;
    let weekly_reviews: Vec<WeeklyReviewCard> = reviews.iter().filter_map(|review| cards.remove(&review.id)).collect();

    Ok(inertia::render("Progress", props! { progress, weekly_reviews }))
}

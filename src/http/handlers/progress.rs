use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::models::{User, WeeklyReview, WeeklyReviewCard};
use crate::weekly_review;

pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Progress"));

    let reviews = WeeklyReview::of(member.id).await?;
    let mut cards = weekly_review::cards_of(member.id, &reviews).await?;
    let weekly_reviews: Vec<WeeklyReviewCard> = reviews.iter().filter_map(|review| cards.remove(&review.id)).collect();

    Ok(inertia::render("Progress", props! { weekly_reviews }))
}

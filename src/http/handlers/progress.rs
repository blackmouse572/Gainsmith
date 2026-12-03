use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;
use crate::progress::{Progress, Range};

#[laravel::query]
pub struct ProgressFilters {
    range: Option<Range>,
}

/// The weight trend, eating against the Daily Target and strength per Exercise, over the chosen range.
pub async fn show(member: Authenticated<User>, Query(filters): Query<ProgressFilters>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Progress"));

    let progress = Progress::of(&member, filters.range.unwrap_or_default()).await?;

    Ok(inertia::render("Progress", props! { progress }))
}

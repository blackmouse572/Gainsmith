use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::onboarding::{self, target_adjustment};
use crate::models::{TargetSource, User};
use crate::onboarding::Step;

pub async fn create() -> Page {
    head::merge(Head::new().title("Use your PT's numbers"));

    inertia::render(
        "onboarding/PtTarget",
        props! { progress => Step::DailyTarget.progress() },
    )
}

pub async fn store(
    member: Authenticated<User>,
    Valid(numbers): Valid<target_adjustment::TargetNumbers>,
) -> laravel::Result<Redirect> {
    target_adjustment::save(&member, numbers, TargetSource::Pt).await?;

    onboarding::show(member).await
}

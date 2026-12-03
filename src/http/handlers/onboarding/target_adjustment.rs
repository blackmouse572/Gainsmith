use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::onboarding::{self, daily_target::Plan};
use crate::models::{DailyTarget, TargetSource, User};
use crate::onboarding::Step;

/// Calories and protein a Member or their PT sets by hand.
#[laravel::input]
#[validate(authenticated)]
pub struct TargetNumbers {
    #[validate(required, between(1200, 6000).message("Enter 1,200 to 6,000 kcal."))]
    pub calories: i64,
    #[validate(required, between(30, 400).message("Enter 30 to 400 g."))]
    pub protein_g: i64,
}

pub async fn create(member: Authenticated<User>) -> laravel::Result<Response> {
    let Some(plan) = Plan::for_member(member.id).await? else {
        return Ok(Redirect::to(Step::BodyStats.path()).into_response());
    };
    head::merge(Head::new().title("Adjust your target"));

    Ok(inertia::render(
        "onboarding/AdjustTarget",
        props! { progress => Step::DailyTarget.progress(), plan => plan },
    )
    .into_response())
}

pub async fn store(member: Authenticated<User>, Valid(numbers): Valid<TargetNumbers>) -> laravel::Result<Redirect> {
    if !has_pt_numbers(member.id).await? {
        save(&member, numbers, TargetSource::Adjusted).await?;
    }

    onboarding::show(member).await
}

pub async fn save(member: &User, numbers: TargetNumbers, source: TargetSource) -> laravel::Result<DailyTarget> {
    create!(DailyTarget {
        user_id: member.id,
        calories: numbers.calories,
        protein_g: numbers.protein_g,
        source,
    })
    .await
}

/// Onboarding never replaces numbers the PT already gave.
pub async fn has_pt_numbers(member_id: i64) -> laravel::Result<bool> {
    Ok(DailyTarget::current(member_id)
        .await?
        .is_some_and(|target| target.source == TargetSource::Pt))
}

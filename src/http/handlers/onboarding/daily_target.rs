use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::onboarding::{self, target_adjustment};
use crate::models::{BodyStats, DailyTarget, Estimate, TargetSource, User, WeighIn};
use crate::onboarding::Step;

/// The calculated Daily Target with the numbers it came from and the pace it sets.
#[derive(Serialize)]
pub struct Plan {
    pub estimate: Estimate,
    pub weight_kg: f64,
    pub goal_weight_kg: f64,
    pub age: i64,
    pub height_cm: f64,
    pub training_days: i64,
    pub weekly_gain_kg: f64,
}

impl Plan {
    /// `None` until the Member has entered their body stats.
    pub async fn for_member(member_id: i64) -> laravel::Result<Option<Self>> {
        let (Some(stats), Some(weigh_in)) = (BodyStats::of(member_id).await?, WeighIn::latest_of(member_id).await?)
        else {
            return Ok(None);
        };
        let estimate = Estimate::for_member(&stats, weigh_in.weight_kg);

        Ok(Some(Self {
            weekly_gain_kg: estimate.weekly_gain_kg(estimate.calories),
            estimate,
            weight_kg: weigh_in.weight_kg,
            goal_weight_kg: stats.goal_weight_kg,
            age: stats.age,
            height_cm: stats.height_cm,
            training_days: stats.training_days,
        }))
    }
}

pub async fn show(member: Authenticated<User>) -> laravel::Result<Response> {
    let Some(plan) = Plan::for_member(member.id).await? else {
        return Ok(Redirect::to(Step::BodyStats.path()).into_response());
    };
    head::merge(Head::new().title("Your Daily Target"));

    Ok(inertia::render(
        "onboarding/DailyTarget",
        props! {
            progress => Step::DailyTarget.progress(),
            plan => plan,
        },
    )
    .into_response())
}

/// Accepts the calculated Daily Target.
pub async fn store(member: Authenticated<User>) -> laravel::Result<Redirect> {
    let Some(plan) = Plan::for_member(member.id).await? else {
        return Ok(Redirect::to(Step::BodyStats.path()));
    };

    if !target_adjustment::has_pt_numbers(member.id).await? {
        create!(DailyTarget {
            user_id: member.id,
            calories: plan.estimate.calories,
            protein_g: plan.estimate.protein_g,
            source: TargetSource::Calculated,
        })
        .await?;
    }

    onboarding::show(member).await
}

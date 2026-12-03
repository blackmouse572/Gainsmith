use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::handlers::onboarding::food_preferences;
use crate::models::{BodyStats, Sex, User, WeighIn};
use crate::onboarding::Step;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBodyStats {
    sex: Sex,
    #[validate(required, between(13, 100).message("Enter an age between 13 and 100."))]
    age: i64,
    #[validate(required, between(120.0, 230.0).message("Enter your height in cm, such as 172."))]
    height_cm: f64,
    #[validate(
        required,
        between(30.0, 250.0).message("That looks off. Enter your weight in kg, such as 58.5."),
        label = "current weight"
    )]
    current_weight_kg: f64,
    #[validate(
        required,
        between(30.0, 250.0).message("Enter a goal weight in kg."),
        gt(current_weight_kg).message("Aim above your current weight."),
        label = "goal weight"
    )]
    goal_weight_kg: f64,
    #[validate(required, between(0, 7).message("Enter 0 to 7 days."))]
    training_days: i64,
    #[validate(required, timezone)]
    time_zone: String,
}

pub async fn edit(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Tell us about your body"));

    let stats = BodyStats::of(member.id).await?;
    let weight = WeighIn::latest_of(member.id).await?.map(|weigh_in| weigh_in.weight_kg);

    Ok(inertia::render(
        "onboarding/BodyStats",
        props! {
            progress => Step::BodyStats.progress(),
            stats => stats,
            current_weight_kg => weight,
            time_zone => &member.time_zone,
        },
    ))
}

/// Saves the body stats and records the starting weight as the Member's first Weigh-in, then asks about food.
pub async fn update(
    Authenticated(mut member): Authenticated<User>,
    Valid(form): Valid<UpdateBodyStats>,
) -> laravel::Result<Redirect> {
    BodyStats::update_or_create(
        BodyStats::user_id.eq(member.id),
        create!(BodyStats {
            sex: form.sex,
            age: form.age,
            height_cm: form.height_cm,
            goal_weight_kg: form.goal_weight_kg,
            training_days: form.training_days,
            ..
        }),
    )
    .await?;

    match WeighIn::latest_of(member.id).await? {
        Some(mut weigh_in) => {
            update!(weigh_in {
                weight_kg: form.current_weight_kg
            })
            .await?;
        }
        None => {
            create!(WeighIn {
                user_id: member.id,
                weight_kg: form.current_weight_kg,
                weighed_at: laravel::now().timestamp(),
            })
            .await?;
        }
    }

    update!(member {
        time_zone: form.time_zone
    })
    .await?;

    Ok(redirect!(food_preferences::edit))
}

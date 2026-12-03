use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{FoodItem, Meal, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FoodItemChange {
    #[validate(required, max_length(80))]
    pub name: String,
    #[validate(max_length(60))]
    pub amount: Option<String>,
    #[validate(required, between(0, 5000).message("Enter 0 to 5,000 kcal."))]
    pub calories: i64,
    #[validate(required, between(0.0, 500.0).message("Enter 0 to 500 g."), label = "protein")]
    pub protein_g: f64,
}

/// Edit on a Meal Card: the Member fixes one Food Item, and the Meal and Day totals follow from it. What the Member
/// enters is no longer a guess.
pub async fn update(
    member: Authenticated<User>,
    mut item: FoodItem,
    Valid(form): Valid<FoodItemChange>,
) -> laravel::Result<Redirect> {
    let meal = Meal::find_or_fail(item.meal_id).await?;
    if meal.user_id != member.id {
        laravel::abort!(404);
    }

    update!(item {
        name: form.name.trim(),
        amount: form.amount.as_deref().unwrap_or_default().trim(),
        calories: form.calories,
        protein_g: (form.protein_g * 10.0).round() / 10.0,
        low_confidence: false
    })
    .await?;

    Ok(Redirect::back())
}

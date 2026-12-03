use laravel::auth::Authenticated;
use laravel::db::Json;
use laravel::model::update;
use laravel::prelude::*;

use crate::agent::meal::{self, DraftItem};
use crate::models::{Activity, Card, Message, User};

#[laravel::input]
#[validate(authenticated)]
pub struct LoggedFood {
    /// Which food on the Suggestion Card, counting from 0.
    #[validate(required, between(0, 9))]
    pub food: i64,
}

/// Log it on a Suggestion Card: records that food as a Meal eaten now, once until it is undone.
pub async fn store(
    member: Authenticated<User>,
    mut message: Message,
    Valid(form): Valid<LoggedFood>,
) -> laravel::Result<Redirect> {
    if message.user_id != member.id {
        laravel::abort!(404);
    }
    let mut cards = message.cards.0.clone();
    let Some(food) = cards
        .iter_mut()
        .find_map(|card| match card {
            Card::Suggestion(card) => Some(card),
            _ => None,
        })
        .and_then(|card| card.foods.get_mut(form.food as usize))
    else {
        laravel::abort!(404);
    };

    if let Some(activity_id) = food.activity_id {
        let logged = Activity::find(activity_id).await?;
        if logged.is_some_and(|activity| !activity.is_undone()) {
            return Ok(Redirect::back());
        }
    }

    let draft = DraftItem {
        name: food.name.clone(),
        amount: food.amount.clone(),
        calories: food.calories as f64,
        protein_g: food.protein_g,
        low_confidence: false,
    };
    let (_, _, activity) = meal::save(&member, message.id, None, &[draft]).await?;
    food.activity_id = Some(activity.id);
    update!(message { cards: Json(cards) }).await?;

    Ok(Redirect::back())
}

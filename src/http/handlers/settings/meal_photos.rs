use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Meal, User};
use crate::photos;

/// "Delete my meal photos": the pictures go, the Meals logged from them stay.
pub async fn destroy(member: Authenticated<User>) -> laravel::Result<Redirect> {
    let meals = Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .filter(Meal::photo_path.is_not_null())
        .get()
        .await?;
    for path in meals.iter().filter_map(|meal| meal.photo_path.as_deref()) {
        photos::forget(member.id, path).await?;
    }
    Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .update()
        .photo_path(None::<String>)
        .await?;

    Ok(Redirect::back().with("status", "Meal photos deleted."))
}

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{Activity, User};

/// Undo, on a Card or on the Activity page: puts things back as they were and keeps the item, marked undone.
pub async fn store(member: Authenticated<User>, activity: Activity) -> laravel::Result<Redirect> {
    if activity.user_id != member.id {
        laravel::abort!(404);
    }
    activity.undo().await?;

    Ok(Redirect::back())
}

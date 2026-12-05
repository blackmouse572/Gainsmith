use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::entries;
use crate::models::{Activity, Subject, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewTime {
    /// The Day and time the Member picked, in their own time zone.
    #[validate(required, date_format("%Y-%m-%dT%H:%M"), label = "time")]
    pub at: String,
}

/// Change time on a Card: moves the Entry the Card logged to another moment, as a change Undo can put back.
pub async fn update(
    member: Authenticated<User>,
    activity: Activity,
    Valid(form): Valid<NewTime>,
) -> laravel::Result<Redirect> {
    let movable = matches!(
        activity.subject_type,
        Subject::Meal | Subject::Workout | Subject::WeighIn
    );
    if activity.user_id != member.id || !movable {
        laravel::abort!(404);
    }
    if activity.is_undone() {
        invalid!(at => "This was undone, so there's nothing to move.");
    }
    let at = match entries::picked(&member, &form.at)? {
        Ok(at) => at,
        Err(message) => invalid!(at => message),
    };

    let moved = db::transaction(async |_tx| {
        entries::move_to(&member, activity.subject_type, activity.subject_id, at, None).await
    })
    .await?;
    if moved.is_none() {
        invalid!(at => "This was removed, so there's nothing to move.");
    }

    Ok(Redirect::back())
}

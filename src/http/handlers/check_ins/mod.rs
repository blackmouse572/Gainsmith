pub mod confirmation;

use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil;

use crate::models::{CheckIn, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CheckInChange {
    #[serde(default)]
    pub enabled: bool,
    #[validate(required, date_format("%H:%M"))]
    pub time: String,
}

/// The toggle and time of a Check-in in Settings. A new time or turning it back on starts from the next time due.
pub async fn update(
    member: Authenticated<User>,
    mut check_in: CheckIn,
    Valid(change): Valid<CheckInChange>,
) -> laravel::Result<Redirect> {
    if check_in.user_id != member.id {
        laravel::abort!(404);
    }

    let time = civil::Time::strptime("%H:%M", &change.time)?;
    let due_at = CheckIn {
        time,
        ..check_in.clone()
    }
    .next_after(laravel::now().timestamp(), &member.time_zone)?;
    update!(check_in {
        enabled: change.enabled,
        time,
        due_at,
    })
    .await?;

    Ok(Redirect::back())
}

/// Removes a reminder the Member asked for, or declines one still waiting for Confirm. Built-ins only turn off.
pub async fn destroy(member: Authenticated<User>, check_in: CheckIn) -> laravel::Result<Redirect> {
    if check_in.user_id != member.id || check_in.is_built_in() {
        laravel::abort!(404);
    }
    check_in.delete().await?;

    Ok(Redirect::back())
}

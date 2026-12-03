use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{CheckIn, User};

/// Confirm on a Confirm Card: the repeating Check-in starts from its next time.
pub async fn store(member: Authenticated<User>, check_in: CheckIn) -> laravel::Result<Redirect> {
    if check_in.user_id != member.id {
        laravel::abort!(404);
    }
    if check_in.confirmed {
        return Ok(Redirect::back());
    }

    let due_at = check_in.next_after(laravel::now().timestamp(), &member.time_zone)?;
    let mut check_in = check_in;
    update!(check_in {
        confirmed: true,
        due_at
    })
    .await?;

    Ok(Redirect::back())
}

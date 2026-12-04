use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::agent::live;
use crate::models::{Author, Message, Status, User};

/// Stop in the composer: the agent drops the reply it is writing, along with the messages steering it.
pub async fn store(member: Authenticated<User>, message: Message) -> laravel::Result<Redirect> {
    if message.user_id != member.id || message.author != Author::Member {
        laravel::abort!(404);
    }
    if message.status != Status::Pending {
        return Ok(Redirect::back());
    }

    let mut message = message;
    update!(message {
        status: Status::Stopped
    })
    .await?;
    update!(Message::query().filter(Message::steers_id.eq(message.id)) {
        status: Status::Stopped,
    })
    .await?;
    live::updated(member.id, message.id).await?;

    Ok(Redirect::back())
}

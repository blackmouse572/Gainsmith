use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::jobs::ProcessMessage;
use crate::models::{Activity, Author, Message, Status, User};

/// Retry on a reply: the agent answers the Member's message again, with any messages that steered it.
pub async fn store(member: Authenticated<User>, message: Message) -> laravel::Result<Redirect> {
    if message.user_id != member.id || message.author != Author::Member || message.steers_id.is_some() {
        laravel::abort!(404);
    }
    match message.status {
        Status::Pending => return Ok(Redirect::back()),
        Status::Failed | Status::Stopped => {}
        Status::Done if has_logged(&message).await? => {
            invalid!(retry => "This reply already logged something. Undo it in Activity first, then try again.");
        }
        Status::Done => {}
    }

    for reply in message.replies().await? {
        reply.delete().await?;
    }
    update!(Message::query().filter(Message::steers_id.eq(message.id)) {
        status: Status::Done,
    })
    .await?;
    let mut message = message;
    update!(message {
        status: Status::Pending,
        awaiting_key: false,
        reaction: None::<String>
    })
    .await?;
    ProcessMessage { message }.dispatch().await?;

    Ok(Redirect::back())
}

/// A reply that logged an Entry or changed something would log it twice, unless it was undone.
async fn has_logged(message: &Message) -> laravel::Result<bool> {
    Ok(Activity::query()
        .filter(Activity::message_id.eq(message.id))
        .get()
        .await?
        .iter()
        .any(|activity| !activity.is_undone()))
}

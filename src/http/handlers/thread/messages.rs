use laravel::auth::Authenticated;
use laravel::model::create;
use laravel::prelude::*;

use crate::jobs::ProcessMessage;
use crate::models::{Author, Intent, Message, Status, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMessage {
    #[validate(required, max_length(2000), label = "message")]
    pub text: String,
    /// Set when the Member answers a Question Card.
    pub intent: Option<Intent>,
    pub about_id: Option<i64>,
}

/// Saves the Member's message and hands it to the agent on the queue.
pub async fn store(member: Authenticated<User>, Valid(form): Valid<NewMessage>) -> laravel::Result<Redirect> {
    if let Some(about_id) = form.about_id {
        let about = Message::find_or_fail(about_id).await?;
        if about.user_id != member.id {
            laravel::abort!(404);
        }
    }

    let message = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text: form.text.trim(),
        status: Status::Pending,
        intent: form.intent,
        about_id: form.about_id,
    })
    .await?;
    ProcessMessage { message }.dispatch().await?;

    Ok(Redirect::back())
}

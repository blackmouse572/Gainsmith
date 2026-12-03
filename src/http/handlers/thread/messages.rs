use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::jobs::ProcessMessage;
use crate::models::{Author, Intent, Message, Status, User};
use crate::photos;

#[laravel::input]
#[validate(authenticated)]
pub struct NewMessage {
    #[validate(max_length(2000), label = "message")]
    pub text: Option<String>,
    /// A plate photo or a PT's plan sheet. Text then becomes an optional caption.
    #[validate(image, max_kilobytes(10240))]
    pub photo: Option<UploadedFile>,
    /// Set when the Member answers a Question Card.
    pub intent: Option<Intent>,
    pub about_id: Option<i64>,
}

/// Saves the Member's message, and its photo on the private disk, and hands it to the agent on the queue.
pub async fn store(member: Authenticated<User>, Valid(form): Valid<NewMessage>) -> laravel::Result<Redirect> {
    let text = form.text.as_deref().map(str::trim).unwrap_or_default();
    if text.is_empty() && form.photo.is_none() {
        invalid!(text => "Write a message or add a photo.");
    }
    if let Some(about_id) = form.about_id {
        let about = Message::find_or_fail(about_id).await?;
        if about.user_id != member.id {
            laravel::abort!(404);
        }
    }
    let photo_path = match &form.photo {
        Some(photo) => Some(photos::store(member.id, photo).await?),
        None => None,
    };

    let message = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text,
        photo_path,
        status: Status::Pending,
        intent: form.intent,
        about_id: form.about_id,
    })
    .await?;
    ProcessMessage { message }.dispatch().await?;

    Ok(Redirect::back())
}

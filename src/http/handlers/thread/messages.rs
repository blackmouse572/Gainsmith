use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::jobs::ProcessMessage;
use crate::models::{Author, Intent, Message, Status, User};
use crate::{entries, photos};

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
    /// An earlier time the Member picked for what the message logs, in their own time zone.
    #[validate(date_format("%Y-%m-%dT%H:%M"), label = "time")]
    pub logged_at: Option<String>,
}

/// Saves the Member's message, and its photo on the private disk, and hands it to the agent on the queue. A text
/// message sent while the agent still works on another steers that reply instead of waiting behind it.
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
    let logged_at = match form.logged_at.as_deref().map(|local| entries::picked(&member, local)) {
        Some(picked) => match picked? {
            Ok(at) => Some(at),
            Err(message) => invalid!(logged_at => message),
        },
        None => None,
    };
    let photo_path = match &form.photo {
        Some(photo) => Some(photos::store(member.id, photo).await?),
        None => None,
    };

    let steering = match (&form.photo, form.intent, form.about_id, logged_at) {
        (None, None, None, None) => Message::running_of(member.id).await?,
        _ => None,
    };

    let message = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text,
        photo_path,
        status: Status::Pending,
        intent: form.intent,
        about_id: form.about_id,
        steers_id: steering.as_ref().map(|running| running.id),
        logged_at,
    })
    .await?;
    match steering {
        None => {
            ProcessMessage { message }.dispatch().await?;
        }
        Some(running) => {
            // The reply may have ended while this message was saved, and then nothing would pick it up...
            let running = Message::find_or_fail(running.id).await?;
            if running.status != Status::Pending {
                ProcessMessage::release_steer(&message).await?;
            }
        }
    }

    Ok(Redirect::back())
}

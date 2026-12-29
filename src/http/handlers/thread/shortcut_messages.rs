use laravel::auth::Authenticated;
use laravel::http::{StatusCode, UploadedFile};
use laravel::prelude::*;
use laravel::task;

use crate::http::handlers::thread::messages;
use crate::models::{Card, Message, Status, User};
use crate::onboarding;

/// The framework ends a request after 30 seconds, so answer before that even when the agent is slower.
const WAIT_MS: i64 = 25_000;
const LOOK_EVERY_MS: i64 = 500;

#[laravel::input]
#[validate(authenticated)]
pub struct ShortcutMessage {
    #[validate(max_length(2000), label = "message")]
    pub text: Option<String>,
    /// A plate photo, sent as a form's file field. Text then becomes an optional caption.
    #[validate(image, max_kilobytes(10240))]
    pub photo: Option<UploadedFile>,
}

/// A message sent from the Member's iPhone Shortcut. It lands in the Thread like any other, and the answer is plain
/// text, so the Shortcut can show it as a notification without picking it apart.
pub async fn store(member: Authenticated<User>, Valid(form): Valid<ShortcutMessage>) -> laravel::Result<Response> {
    if onboarding::next_step(member.id).await?.is_some() {
        return Ok("Open Gainsmith and finish setting up first.".with_status(StatusCode::CONFLICT));
    }
    let text = form.text.as_deref().map(str::trim).unwrap_or_default();
    if text.is_empty() && form.photo.is_none() {
        return Ok("I didn't catch that, so nothing was logged.".with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let message = match &form.photo {
        Some(photo) => messages::send_photo(&member, text, photo).await?,
        None => messages::send_text(&member, text).await?,
    };

    Ok(answer_to(message.id).await?.into_response())
}

/// Waits for the agent's reply, for as long as a Shortcut can.
async fn answer_to(message_id: i64) -> laravel::Result<String> {
    for _ in 0..WAIT_MS / LOOK_EVERY_MS {
        let message = Message::find_or_fail(message_id).await?;
        match message.status {
            Status::Pending => {}
            Status::Stopped => return Ok("Stopped.".into()),
            Status::Done | Status::Failed => {
                // A message that steered another one is answered by that one's reply, which may still be coming...
                let answered = message.steers_id.unwrap_or(message.id);
                if let Some(reply) = Message::first_where(Message::reply_to_id.eq(answered)).await? {
                    return Ok(spoken(&reply));
                }
            }
        }
        task::sleep(LOOK_EVERY_MS.milliseconds()).await;
    }

    Ok("Got it. The reply will be in your Thread in a moment.".into())
}

/// The reply as one plain text, with what its Cards ask of the Member.
fn spoken(reply: &Message) -> String {
    let asks = reply.cards.iter().filter_map(|card| match card {
        Card::Question(card) => Some(format!("{} Open Gainsmith to answer.", card.question)),
        Card::FollowUp(card) => Some(card.question.clone()),
        Card::Plan(_) | Card::Confirm(_) => Some("Open Gainsmith to confirm.".into()),
        Card::FixAiKey(card) => Some(format!("{}. {}", card.title, card.text)),
        _ => None,
    });
    let text = std::iter::once(reply.text.clone())
        .chain(asks)
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    if text.is_empty() {
        "Done. Open Gainsmith to see the reply.".into()
    } else {
        text
    }
}

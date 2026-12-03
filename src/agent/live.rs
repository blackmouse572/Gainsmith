//! What the Thread page hears while the agent works, on the Member's private channel.

use laravel::broadcast;
use serde_json::json;

pub fn channel(member_id: i64) -> String {
    format!("members.{member_id}")
}

/// A piece of the reply to `message_id` as the main model writes it.
pub async fn delta(member_id: i64, message_id: i64, text: &str) -> laravel::Result<()> {
    broadcast::private(channel(member_id))
        .send_now("reply.delta", json!({ "message_id": message_id, "text": text }))
        .await
}

/// The Thread changed: a reply or Card is saved, so the page reloads its messages.
pub async fn updated(member_id: i64, message_id: i64) -> laravel::Result<()> {
    broadcast::private(channel(member_id))
        .send_now("thread.updated", json!({ "message_id": message_id }))
        .await
}

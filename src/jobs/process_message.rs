use laravel::container::Inject;
use laravel::model::{create, update};
use laravel::queue::{Queueable, job};

use crate::agent::{self, live};
use crate::ai::AiClient;
use crate::models::{Author, Message, Status, User};

/// Runs the agent on a Member message and saves its reply, so the request that sent it returns at once.
#[derive(Queueable)]
pub struct ProcessMessage {
    pub message: Message,
}

impl ProcessMessage {
    /// Sends the messages a key failure kept back to the agent again, once the Member's key works.
    pub async fn retry_awaiting_key(member_id: i64) -> laravel::Result<()> {
        for mut message in Message::awaiting_key_of(member_id).await? {
            update!(message {
                awaiting_key: false,
                status: Status::Pending
            })
            .await?;
            ProcessMessage { message }.dispatch().await?;
        }

        Ok(())
    }
}

#[job(name = "thread.process_message")]
impl ProcessMessage {
    async fn handle(self, ai: Inject<dyn AiClient>) -> laravel::Result<()> {
        let mut message = self.message;
        let member = User::find_or_fail(message.user_id).await?;

        let reply = agent::respond(&*ai, &member, &message).await?;
        let status = if reply.failed { Status::Failed } else { Status::Done };

        let cards = reply.cards;
        create!(Message {
            user_id: member.id,
            author: Author::Agent,
            text: reply.text,
            status,
            reply_to_id: Some(message.id),
            cards: (laravel::db::Json(cards)),
        })
        .await?;
        let awaiting_key = reply.awaiting_key;
        update!(message { status, awaiting_key }).await?;

        live::updated(member.id, message.id).await
    }
}

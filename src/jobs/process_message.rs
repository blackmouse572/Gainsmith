use std::sync::Arc;

use laravel::container::Inject;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::task;

use crate::agent::{self, live};
use crate::ai::AiClient;
use crate::models::{Activity, Author, Message, Status, User};

/// How often a running reply looks for a Stop or a steering message.
const WATCH_EVERY_MS: i64 = 700;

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

    /// Hands a steering message that arrived too late to fold in to the agent as a message of its own.
    pub async fn release_steer(steer: &Message) -> laravel::Result<()> {
        let released = update!(Message::query()
            .filter(Message::id.eq(steer.id))
            .filter(Message::status.eq(Status::Pending))
            .filter(!Message::steers_id.is_null()) {
            steers_id: None::<i64>,
        })
        .await?;
        if released == 1 {
            let message = Message::find_or_fail(steer.id).await?;
            ProcessMessage { message }.dispatch().await?;
        }

        Ok(())
    }

    /// Ends a message the job could not answer, so the Thread shows a failed reply instead of working forever.
    pub async fn give_up(self) -> laravel::Result<()> {
        let Some(mut message) = Message::find(self.message.id).await? else {
            return Ok(());
        };
        if message.status != Status::Pending {
            return Ok(());
        }

        create!(Message {
            user_id: message.user_id,
            author: Author::Agent,
            text: "Something went wrong on my side while answering this. Try again in a moment.",
            status: Status::Failed,
            reply_to_id: Some(message.id),
        })
        .await?;
        update!(message { status: Status::Failed }).await?;
        release_steers(&message).await?;

        live::updated(message.user_id, message.id).await
    }
}

// A reply can take the decision model, the main model and a tool loop, which slow models stretch past a minute.
#[job(name = "thread.process_message", timeout = 5.minutes())]
impl ProcessMessage {
    async fn handle(self, ai: Inject<dyn AiClient>) -> laravel::Result<()> {
        let Some(mut message) = Message::find(self.message.id).await? else {
            return Ok(());
        };
        if message.status != Status::Pending {
            return Ok(());
        }
        let member = User::find_or_fail(message.user_id).await?;
        let ai: Arc<dyn AiClient> = ai.into();

        // A steering message restarts the turn with it folded in, until the turn has logged something...
        let reply = 'turn: loop {
            fold_steers(&message).await?;
            let asked = with_steers(&message).await?;
            // The agent's future is deep, so it lives on the heap rather than the worker's stack...
            let mut responding = Box::pin(agent::respond(&ai, &member, &asked));
            loop {
                task::select! {
                    reply = &mut responding => break 'turn reply?,
                    interruption = interrupted(&message) => match interruption? {
                        Interruption::Stopped => return live::updated(member.id, message.id).await,
                        // ...which the agent may have done since `interrupted` looked, so look again before
                        // dropping the turn; if it did, the turn runs on to its reply instead.
                        Interruption::Steered if can_start_over(&message).await? => {
                            live::updated(member.id, message.id).await?;
                            continue 'turn;
                        }
                        Interruption::Steered => {}
                    },
                }
            }
        };
        let status = if reply.failed { Status::Failed } else { Status::Done };
        let reaction = reply.reaction().map(str::to_owned);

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
        update!(message {
            status,
            awaiting_key,
            reaction
        })
        .await?;
        release_steers(&message).await?;

        live::updated(member.id, message.id).await
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        self.give_up().await
    }
}

async fn release_steers(message: &Message) -> laravel::Result<()> {
    for steer in message.steers().await? {
        if steer.status == Status::Pending {
            ProcessMessage::release_steer(&steer).await?;
        }
    }

    Ok(())
}

enum Interruption {
    Stopped,
    Steered,
}

/// Waits until the Member stops the reply, or steers it while it can still start over.
async fn interrupted(message: &Message) -> laravel::Result<Interruption> {
    loop {
        task::sleep(WATCH_EVERY_MS.milliseconds()).await;
        let now = Message::find_or_fail(message.id).await?;
        if now.status == Status::Stopped {
            return Ok(Interruption::Stopped);
        }
        if has_new_steers(message).await? && can_start_over(message).await? {
            return Ok(Interruption::Steered);
        }
    }
}

async fn has_new_steers(message: &Message) -> laravel::Result<bool> {
    Ok(message
        .steers()
        .await?
        .iter()
        .any(|steer| steer.status == Status::Pending))
}

/// Starting over is safe only while the turn has logged nothing, or the Entry would be logged twice.
async fn can_start_over(message: &Message) -> laravel::Result<bool> {
    Ok(Activity::query()
        .filter(Activity::message_id.eq(message.id))
        .first()
        .await?
        .is_none())
}

/// Takes the steering messages waiting for this turn into it.
async fn fold_steers(message: &Message) -> laravel::Result<()> {
    if !can_start_over(message).await? {
        return Ok(());
    }
    update!(Message::query()
        .filter(Message::steers_id.eq(message.id))
        .filter(Message::status.eq(Status::Pending)) {
        status: Status::Done,
    })
    .await?;

    Ok(())
}

/// The message as the agent reads it: its own text followed by every steering message folded into it.
async fn with_steers(message: &Message) -> laravel::Result<Message> {
    let mut asked = message.clone();
    let steers: Vec<String> = message
        .steers()
        .await?
        .into_iter()
        .filter(|steer| steer.status == Status::Done)
        .map(|steer| steer.text)
        .collect();
    if !steers.is_empty() {
        asked.text = std::iter::once(message.text.clone())
            .chain(steers)
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
    }

    Ok(asked)
}

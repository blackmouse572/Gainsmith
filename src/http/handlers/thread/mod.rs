mod cards;
pub mod messages;
pub mod photos;
pub mod reactions;
pub mod retries;
pub mod shortcut_messages;
pub mod stops;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use laravel::prelude::*;

use crate::day;
use crate::http::handlers::context::Context;
use crate::models::{AiConnection, Card, Message, User};

/// How many recent messages the Thread opens with.
const RECENT: u64 = 50;

#[laravel::auth::page(home)]
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Thread"));

    let messages = Message::thread_of(member.id, RECENT)
        .await?
        .into_iter()
        .filter(|message| !is_superseded(message))
        .collect();
    let messages = with_fixed_key_cards(cards::refresh(&member, messages).await?).await?;
    let composer = Composer {
        model: AiConnection::of(member.id)
            .await?
            .and_then(|connection| connection.main_model),
        channel: crate::agent::live::channel(member.id),
        time_zone: member.time_zone.clone(),
        earliest: earliest(&member)?,
        reactions: reactions::REACTIONS,
    };

    let context = Context::of(member.id).await?;

    Ok(inertia::render("Thread", props! { messages, composer, context }))
}

#[derive(Serialize)]
struct Composer {
    model: Option<String>,
    channel: String,
    time_zone: String,
    earliest: String,
    reactions: [&'static str; 6],
}

/// Where the composer's and the Cards' time pickers start: the beginning of the earliest Day an Entry may be in.
fn earliest(member: &User) -> laravel::Result<String> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    let first = today.checked_sub(day::MOST_DAYS_BACK.days())?;

    Ok(day::starts_at(first, &member.time_zone)?
        .in_tz(&member.time_zone)?
        .strftime("%Y-%m-%dT%H:%M")
        .to_string())
}

/// A Check-in replaced by a newer one of the same kind before the Member answered leaves the Thread.
fn is_superseded(message: &Message) -> bool {
    message
        .cards
        .iter()
        .any(|card| matches!(card, Card::CheckIn(card) if card.superseded))
}

/// Marks the Fix your AI key Cards whose message no longer waits for a key, because the Member fixed it.
async fn with_fixed_key_cards(mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let Some(member_id) = messages.first().map(|message| message.user_id) else {
        return Ok(messages);
    };
    let waiting: Vec<i64> = Message::awaiting_key_of(member_id)
        .await?
        .into_iter()
        .map(|message| message.id)
        .collect();
    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        if let Card::FixAiKey(card) = card {
            card.fixed = !waiting.contains(&card.message_id);
        }
    }

    Ok(messages)
}

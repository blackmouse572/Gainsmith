pub mod messages;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::http::handlers::context::Context;
use crate::models::{Activity, AiConnection, Card, Message, User};

/// How many recent messages the Thread opens with.
const RECENT: u64 = 50;

#[laravel::auth::page(home)]
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Thread"));

    let messages = with_undone_cards(Message::thread_of(member.id, RECENT).await?).await?;
    let composer = Composer {
        model: AiConnection::of(member.id)
            .await?
            .and_then(|connection| connection.main_model),
        channel: crate::agent::live::channel(member.id),
        time_zone: member.time_zone.clone(),
    };

    let context = Context::of(member.id).await?;

    Ok(inertia::render("Thread", props! { messages, composer, context }))
}

#[derive(Serialize)]
struct Composer {
    model: Option<String>,
    channel: String,
    time_zone: String,
}

/// Marks the Weigh-in Cards whose Activity item the Member has undone since.
async fn with_undone_cards(mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let activity_ids: Vec<i64> = messages
        .iter()
        .flat_map(|message| message.cards.iter())
        .filter_map(|card| match card {
            Card::WeighIn(card) => Some(card.activity_id),
            Card::Question(_) | Card::Remembered(_) => None,
        })
        .collect();
    if activity_ids.is_empty() {
        return Ok(messages);
    }

    let undone: Vec<i64> = Activity::query()
        .filter(Activity::id.is_in(activity_ids))
        .filter(Activity::undone_at.is_not_null())
        .get()
        .await?
        .into_iter()
        .map(|activity| activity.id)
        .collect();
    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        if let Card::WeighIn(card) = card {
            card.undone = undone.contains(&card.activity_id);
        }
    }

    Ok(messages)
}

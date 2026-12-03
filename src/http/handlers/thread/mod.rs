pub mod messages;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Activity, AiConnection, Card, CheckIn, ConfirmState, Message, User};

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
    let messages = with_confirm_states(with_undone_cards(messages).await?).await?;
    let composer = Composer {
        model: AiConnection::of(member.id)
            .await?
            .and_then(|connection| connection.main_model),
        channel: crate::agent::live::channel(member.id),
        time_zone: member.time_zone.clone(),
    };

    Ok(inertia::render("Thread", props! { messages, composer }))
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
            _ => None,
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

/// A Check-in replaced by a newer one of the same kind before the Member answered leaves the Thread.
fn is_superseded(message: &Message) -> bool {
    message
        .cards
        .iter()
        .any(|card| matches!(card, Card::CheckIn(card) if card.superseded))
}

/// Confirm Cards show whether the Member confirmed the Check-in, or cancelled it.
async fn with_confirm_states(mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let check_in_ids: Vec<i64> = messages
        .iter()
        .flat_map(|message| message.cards.iter())
        .filter_map(|card| match card {
            Card::Confirm(card) => Some(card.check_in_id),
            _ => None,
        })
        .collect();
    if check_in_ids.is_empty() {
        return Ok(messages);
    }

    let check_ins = CheckIn::query().filter(CheckIn::id.is_in(check_in_ids)).get().await?;
    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        if let Card::Confirm(card) = card {
            card.state = match check_ins.iter().find(|check_in| check_in.id == card.check_in_id) {
                Some(check_in) if check_in.confirmed => ConfirmState::Confirmed,
                Some(_) => ConfirmState::Pending,
                None => ConfirmState::Cancelled,
            };
        }
    }

    Ok(messages)
}

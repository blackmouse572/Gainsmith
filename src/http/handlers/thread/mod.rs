pub mod messages;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{Activity, AiConnection, Card, Message, PlanCardState, TrainingPlan, User};

/// How many recent messages the Thread opens with.
const RECENT: u64 = 50;

#[laravel::auth::page(home)]
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Thread"));

    let messages = with_live_cards(Message::thread_of(member.id, RECENT).await?).await?;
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

/// Brings Cards up to date with what happened since they were sent: undone Weigh-ins, confirmed or cancelled plans.
async fn with_live_cards(mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let cards = || messages.iter().flat_map(|message| message.cards.iter());
    let activity_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::WeighIn(card) => Some(card.activity_id),
            _ => None,
        })
        .collect();
    let plan_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::Plan(card) => Some(card.training_plan_id),
            _ => None,
        })
        .collect();

    let undone: Vec<i64> = if activity_ids.is_empty() {
        Vec::new()
    } else {
        Activity::query()
            .filter(Activity::id.is_in(activity_ids))
            .filter(Activity::undone_at.is_not_null())
            .get()
            .await?
            .into_iter()
            .map(|activity| activity.id)
            .collect()
    };
    let plans: Vec<TrainingPlan> = if plan_ids.is_empty() {
        Vec::new()
    } else {
        TrainingPlan::query()
            .filter(TrainingPlan::id.is_in(plan_ids))
            .get()
            .await?
    };

    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        match card {
            Card::WeighIn(card) => card.undone = undone.contains(&card.activity_id),
            Card::Plan(card) => {
                card.state = match plans.iter().find(|plan| plan.id == card.training_plan_id) {
                    None => PlanCardState::Cancelled,
                    Some(plan) if plan.replaced_at.is_some() => PlanCardState::Replaced,
                    Some(plan) if plan.confirmed_at.is_some() => PlanCardState::Saved,
                    Some(_) => PlanCardState::Pending,
                }
            }
            Card::Question(_) | Card::PlannedDay(_) => {}
        }
    }

    Ok(messages)
}

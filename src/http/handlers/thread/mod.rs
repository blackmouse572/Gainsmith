mod cards;
pub mod messages;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::http::handlers::context::Context;
use crate::models::{AiConnection, Message, User};

/// How many recent messages the Thread opens with.
const RECENT: u64 = 50;

#[laravel::auth::page(home)]
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Thread"));

    let messages = cards::refresh(&member, Message::thread_of(member.id, RECENT).await?).await?;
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

pub mod time;
pub mod undo;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::time::civil;
use serde::Serialize;

use crate::day;
use crate::models::{Action, Activity, Message, Subject, User};

/// How many changes the page lists.
const MOST: u64 = 200;

/// Every change the app made, newest first, each with the message that caused it and Undo.
pub async fn index(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Activity"));

    let activities = Activity::query()
        .filter(Activity::user_id.eq(member.id))
        .order_by(Activity::id.desc())
        .limit(MOST)
        .get()
        .await?;
    let message_ids: Vec<i64> = activities.iter().filter_map(|activity| activity.message_id).collect();
    let (messages, replies) = if message_ids.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        (
            Message::query()
                .filter(Message::id.is_in(message_ids.clone()))
                .get()
                .await?,
            Message::query()
                .filter(Message::reply_to_id.is_in(message_ids))
                .get()
                .await?,
        )
    };

    let mut items = Vec::with_capacity(activities.len());
    for activity in activities {
        let source = match messages.iter().find(|message| Some(message.id) == activity.message_id) {
            Some(message) => Some(Source {
                message_id: message.id,
                text: message.text.clone(),
                time: day::clock(message.created_at, &member.time_zone)?,
                reply: replies
                    .iter()
                    .find(|reply| reply.reply_to_id == Some(message.id))
                    .map(|reply| reply.text.clone()),
            }),
            None => None,
        };
        items.push(Item {
            id: activity.id,
            subject: activity.subject_type,
            action: activity.action,
            summary: activity.summary,
            day: day::of(activity.created_at, &member.time_zone)?,
            time: day::clock(activity.created_at, &member.time_zone)?,
            undone_time: match activity.undone_at {
                Some(at) => Some(day::clock(at, &member.time_zone)?),
                None => None,
            },
            source,
        });
    }
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;

    Ok(inertia::render("Activity", props! { activities => items, today }))
}

#[derive(Serialize)]
struct Item {
    id: i64,
    subject: Subject,
    action: Action,
    summary: String,
    /// The Day the change was made.
    day: civil::Date,
    time: String,
    /// When the Member undid it, or `None` while it stands.
    undone_time: Option<String>,
    source: Option<Source>,
}

/// The Member message that caused the change, and what the app answered.
#[derive(Serialize)]
struct Source {
    message_id: i64,
    text: String,
    time: String,
    reply: Option<String>,
}

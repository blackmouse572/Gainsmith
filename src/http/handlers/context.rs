use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{BodyStats, DailyTarget, Memory, Message, PlanOutline, TrainingPlan, User, WeighIn};

pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Context"));

    Ok(inertia::render(
        "Context",
        props! { context => Context::of(member.id).await? },
    ))
}

/// How many recent photos Context shows.
const RECENT_PHOTOS: u64 = 12;

/// Everything the agent uses about the Member, as the Context page and the Thread's WorkPanel show it.
#[derive(Debug, Serialize)]
pub struct Context {
    memories: Vec<Memory>,
    daily_target: Option<DailyTarget>,
    body: Option<Body>,
    training_plan: Option<PlanOutline>,
    photos: Vec<Photo>,
}

/// A photo the Member sent in the Thread, newest first. Undone Meals take theirs with them.
#[derive(Debug, Serialize)]
struct Photo {
    url: String,
    caption: String,
    sent_at: Timestamp,
}

impl Photo {
    async fn recent(member_id: i64) -> laravel::Result<Vec<Self>> {
        Ok(Message::query()
            .filter(Message::user_id.eq(member_id))
            .filter(Message::photo_path.is_not_null())
            .order_by(Message::id.desc())
            .limit(RECENT_PHOTOS)
            .get()
            .await?
            .into_iter()
            .map(|message| Self {
                url: format!("/messages/{}/photo", message.id),
                caption: message.text,
                sent_at: message.created_at,
            })
            .collect())
    }
}

impl Context {
    pub async fn of(member_id: i64) -> laravel::Result<Self> {
        Ok(Self {
            memories: Memory::of(member_id).await?,
            daily_target: DailyTarget::current(member_id).await?,
            body: Body::of(member_id).await?,
            training_plan: match TrainingPlan::current(member_id).await? {
                Some(plan) => Some(plan.outline().await?),
                None => None,
            },
            photos: Photo::recent(member_id).await?,
        })
    }
}

#[derive(Debug, Serialize)]
struct Body {
    /// The average of the last 7 days' Weigh-ins, or the latest Weigh-in when there are none that recent.
    weight_kg: f64,
    weigh_ins_this_week: usize,
    weighed_at: Timestamp,
    started_kg: f64,
    started_at: Timestamp,
    height_cm: f64,
    goal_weight_kg: f64,
}

impl Body {
    async fn of(member_id: i64) -> laravel::Result<Option<Self>> {
        let (Some(stats), Some(latest)) = (BodyStats::of(member_id).await?, WeighIn::latest_of(member_id).await?)
        else {
            return Ok(None);
        };
        let first = WeighIn::query()
            .filter(WeighIn::user_id.eq(member_id))
            .order_by(WeighIn::weighed_at.asc())
            .order_by(WeighIn::id.asc())
            .first()
            .await?
            .unwrap_or_else(|| latest.clone());
        let this_week = WeighIn::query()
            .filter(WeighIn::user_id.eq(member_id))
            .filter(WeighIn::weighed_at.ge(laravel::now().minus(7.days()).timestamp()))
            .get()
            .await?;

        let weight_kg = if this_week.is_empty() {
            latest.weight_kg
        } else {
            this_week.iter().map(|weigh_in| weigh_in.weight_kg).sum::<f64>() / this_week.len() as f64
        };

        Ok(Some(Self {
            weight_kg: (weight_kg * 10.0).round() / 10.0,
            weigh_ins_this_week: this_week.len(),
            weighed_at: latest.weighed_at,
            started_kg: first.weight_kg,
            started_at: first.weighed_at,
            height_cm: stats.height_cm,
            goal_weight_kg: stats.goal_weight_kg,
        }))
    }
}

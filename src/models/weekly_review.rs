use laravel::model::model;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

/// One Sunday's look back at the Member's week: weight trend, eating against the Daily Target and Workouts, and
/// the Daily Target change it proposed, if any. See [`crate::weekly_review`].
#[model(table = "weekly_reviews")]
pub struct WeeklyReview {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    /// 1 for the Member's first Weekly Review.
    pub week: i64,
    /// The first and last Day the review covers.
    pub starts_on: civil::Date,
    pub ends_on: civil::Date,
    pub status: ReviewStatus,
    /// This week's average Weigh-in.
    pub average_kg: Option<f64>,
    /// This week's average against last week's.
    pub change_kg: Option<f64>,
    /// Days with at least one Meal; the averages cover only these.
    pub logged_days: i64,
    pub average_calories: i64,
    pub average_protein_g: i64,
    pub target_calories: i64,
    pub target_protein_g: i64,
    pub workouts: i64,
    /// Planned Days in the week, when the Member has a Training Plan.
    pub planned_workouts: Option<i64>,
    pub proposed_calories: Option<i64>,
    pub proposal: Option<Proposal>,
    /// The Activity item recorded when the Member applied the proposal.
    pub activity_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    OnTrack,
    OffTrack,
    /// Fewer than two weeks of Weigh-ins, so there is no trend to judge.
    TooEarly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Proposal {
    Pending,
    Applied,
    Kept,
}

impl WeeklyReview {
    /// The Member's Weekly Reviews, newest first.
    pub async fn of(member_id: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::ends_on.desc())
            .order_by(Self::id.desc())
            .get()
            .await
    }

    /// "Up 0.1 kg this week, aiming for 0.25–0.5".
    pub fn title(&self) -> String {
        match (self.change_kg, self.average_kg) {
            (_, None) => "No Weigh-ins this week".into(),
            (None, Some(average)) => format!("{average:.1} kg this week. A trend needs two weeks of Weigh-ins"),
            (Some(change), Some(average)) if change.abs() < 0.05 => {
                format!("Weight flat this week at {average:.1} kg")
            }
            (Some(change), Some(_)) => format!(
                "{} {} kg this week, aiming for 0.25–0.5",
                if change > 0.0 { "Up" } else { "Down" },
                kg(change.abs())
            ),
        }
    }
}

/// 0.25 → "0.25", 0.1 → "0.1".
pub fn kg(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0');

    text.strip_suffix('.').unwrap_or(text).to_owned()
}

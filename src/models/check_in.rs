use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::check_ins;
use crate::models::User;

/// A question the agent posts into the Thread on its own, once or on repeat. See [`crate::check_ins`].
#[model(table = "check_ins")]
pub struct CheckIn {
    pub id: i64,
    pub user_id: i64,
    pub kind: CheckInKind,
    /// What a reminder says; built-in Check-ins write their own message when they post.
    pub text: Option<String>,
    /// The local time of day it posts, in the Member's time zone.
    pub time: civil::Time,
    pub repeats: Repeats,
    /// Monday is 1 and Sunday 7, for weekly Check-ins.
    pub weekday: Option<i64>,
    pub enabled: bool,
    /// A repeating reminder waits for the Member's Confirm before it runs.
    pub confirmed: bool,
    pub due_at: Timestamp,
    /// The Member message that asked for it.
    pub message_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CheckInKind {
    WeighIn,
    Evening,
    Reminder,
    /// The afternoon nudge, posted only when the Member is behind pace.
    Pace,
    WeeklyReview,
    /// Asks what the Member had for lunch, posted only when no lunch is logged by then.
    Lunch,
}

impl CheckInKind {
    pub const BUILT_IN: [CheckInKind; 5] = [
        CheckInKind::WeighIn,
        CheckInKind::Lunch,
        CheckInKind::Pace,
        CheckInKind::Evening,
        CheckInKind::WeeklyReview,
    ];

    pub fn title(self) -> &'static str {
        match self {
            CheckInKind::WeighIn => "Weigh-in reminder",
            CheckInKind::Evening => "Evening check-in",
            CheckInKind::Reminder => "Reminder",
            CheckInKind::WeeklyReview => "Weekly Review",
            CheckInKind::Pace => "Afternoon check",
            CheckInKind::Lunch => "Lunch nudge",
        }
    }

    fn default_time(self) -> civil::Time {
        match self {
            CheckInKind::WeighIn => civil::time(7, 0, 0, 0),
            CheckInKind::Lunch => civil::time(13, 30, 0, 0),
            CheckInKind::Pace => civil::time(15, 0, 0, 0),
            CheckInKind::Evening | CheckInKind::Reminder => civil::time(21, 30, 0, 0),
            CheckInKind::WeeklyReview => civil::time(20, 0, 0, 0),
        }
    }

    /// The Weekly Review posts on the last Day of the Member's week; the other built-ins every day.
    fn default_weekday(self, member: &User) -> Option<i64> {
        (self == CheckInKind::WeeklyReview).then(|| member.week_starts.review_weekday())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Repeats {
    Once,
    Daily,
    Weekly,
}

impl CheckIn {
    pub fn is_built_in(&self) -> bool {
        self.kind != CheckInKind::Reminder
    }

    /// "07:00", the time the Member set.
    pub fn clock(&self) -> String {
        self.time.strftime("%H:%M").to_string()
    }

    /// The next time it posts after `after`, from its time of day rather than when it last ran.
    pub fn next_after(&self, after: Timestamp, time_zone: &str) -> laravel::Result<Timestamp> {
        let weekday = (self.repeats == Repeats::Weekly).then_some(self.weekday).flatten();

        check_ins::next_after(self.time, weekday, after, time_zone)
    }

    /// The Member's Check-ins: built-ins first, then the reminders they confirmed, by time of day.
    pub async fn of(member_id: i64) -> laravel::Result<Vec<Self>> {
        let mut check_ins = Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::confirmed.eq(true))
            .order_by(Self::time.asc())
            .get()
            .await?;
        check_ins.sort_by_key(|check_in| !check_in.is_built_in());

        Ok(check_ins)
    }

    /// Adds the morning Weigh-in reminder, the Lunch nudge, the afternoon pace check, the evening Check-in and the Weekly Review,
    /// unless the Member has them already.
    pub async fn add_built_ins(member: &User) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        let existing: Vec<CheckInKind> = Self::query()
            .filter(Self::user_id.eq(member.id))
            .filter(Self::kind.ne(CheckInKind::Reminder))
            .get()
            .await?
            .into_iter()
            .map(|check_in| check_in.kind)
            .collect();

        for kind in CheckInKind::BUILT_IN
            .into_iter()
            .filter(|kind| !existing.contains(kind))
        {
            let (time, weekday) = (kind.default_time(), kind.default_weekday(member));
            create!(CheckIn {
                user_id: member.id,
                kind,
                text: None::<String>,
                time,
                repeats: if weekday.is_some() {
                    Repeats::Weekly
                } else {
                    Repeats::Daily
                },
                weekday,
                enabled: true,
                confirmed: true,
                due_at: check_ins::next_after(time, weekday, now, &member.time_zone)?,
                message_id: None::<i64>,
            })
            .await?;
        }

        Ok(())
    }

    /// Moves the Weekly Review to the last Day of the Member's week, after they change when it starts.
    pub async fn follow_week_start(member: &User) -> laravel::Result<()> {
        let review = Self::query()
            .filter(Self::user_id.eq(member.id))
            .filter(Self::kind.eq(CheckInKind::WeeklyReview))
            .first()
            .await?;
        let Some(mut review) = review else {
            return Ok(());
        };
        let weekday = Some(member.week_starts.review_weekday());
        let due_at = check_ins::next_after(review.time, weekday, laravel::now().timestamp(), &member.time_zone)?;
        update!(review { weekday, due_at }).await?;

        Ok(())
    }
}

//! Moving a logged Entry to another time: from the Change time button on its Card, or a correction in words.

use laravel::model::update;
use laravel::time::{Timestamp, civil};

use crate::day;
use crate::models::{Action, Activity, Meal, Slot, Snapshot, Subject, User, WeighIn, Workout};

/// Moves the Member's Meal, Workout or Weigh-in to `at` and records the change with the Entry as it was, so Undo
/// puts it back. `None` when the Member has no such Entry. Run it inside a transaction.
pub async fn move_to(
    member: &User,
    subject: Subject,
    id: i64,
    at: Timestamp,
    message_id: Option<i64>,
) -> laravel::Result<Option<Activity>> {
    let tz = &member.time_zone;
    let (before, what) = match subject {
        Subject::Meal => {
            let Some(mut meal) = Meal::query()
                .filter(Meal::id.eq(id))
                .filter(Meal::user_id.eq(member.id))
                .first()
                .await?
            else {
                return Ok(None);
            };
            let before = Snapshot::of_meal(&meal).await?;
            let was = meal.eaten_at.in_tz(tz)?;
            let now = at.in_tz(tz)?;
            // A slot the clock picked follows the new time; one the Member named stays.
            let slot = if meal.slot == Slot::at(was.hour(), was.minute()) {
                Slot::at(now.hour(), now.minute())
            } else {
                meal.slot
            };
            update!(meal {
                eaten_at: at,
                day: day::of(at, tz)?,
                slot
            })
            .await?;
            (before, slot_name(slot))
        }
        Subject::Workout => {
            let Some(mut workout) = Workout::query()
                .filter(Workout::id.eq(id))
                .filter(Workout::user_id.eq(member.id))
                .first()
                .await?
            else {
                return Ok(None);
            };
            let before = Snapshot::of_workout(&workout).await?;
            update!(workout { performed_at: at }).await?;
            (before, "the Workout")
        }
        Subject::WeighIn => {
            let Some(mut weigh_in) = WeighIn::query()
                .filter(WeighIn::id.eq(id))
                .filter(WeighIn::user_id.eq(member.id))
                .first()
                .await?
            else {
                return Ok(None);
            };
            let before = Snapshot::of_weigh_in(&weigh_in);
            update!(weigh_in { weighed_at: at }).await?;
            (before, "the Weigh-in")
        }
        Subject::Memory | Subject::DailyTarget => return Ok(None),
    };

    let summary = format!("Moved {what} to {}", when(at, member)?);
    let activity = Activity::record_change(member.id, message_id, Action::Changed, before, id, summary).await?;

    Ok(Some(activity))
}

/// "yesterday 07:30", the Day and local time an Entry is at, as the Member reads it.
pub fn when(at: Timestamp, member: &User) -> laravel::Result<String> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;

    Ok(format!(
        "{} {}",
        day::label(day::of(at, &member.time_zone)?, today),
        day::clock(at, &member.time_zone)?
    ))
}

/// A local time the Member picked, like "2026-12-04T07:30", as an instant: never in the future and no more than
/// [`day::MOST_DAYS_BACK`] Days ago. The error is a message for the form field.
pub fn picked(member: &User, local: &str) -> laravel::Result<Result<Timestamp, &'static str>> {
    let at = civil::DateTime::strptime("%Y-%m-%dT%H:%M", local)?
        .in_tz(&member.time_zone)?
        .timestamp();
    let now = laravel::now().timestamp();
    if at > now {
        return Ok(Err("Pick a time that has already happened."));
    }
    if day::When::default()
        .picked(Some(at))
        .moment(now, &member.time_zone)?
        .is_none()
    {
        return Ok(Err("You can log up to 30 days back."));
    }

    Ok(Ok(at))
}

fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::Breakfast => "breakfast",
        Slot::Lunch => "lunch",
        Slot::Dinner => "dinner",
        Slot::Snack => "the snack",
    }
}

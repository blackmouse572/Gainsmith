//! The Check-ins engine. Every minute it posts the Check-ins that are due into their Member's Thread, keeping to
//! the Member's quiet hours and at most three a Day. A Check-in that can't post when it is due never queues up:
//! it moves on to its next time, and an unanswered one is replaced by the next of the same kind.

use laravel::db::Json;
use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan, civil};

use crate::agent::live;
use crate::day;
use crate::models::{
    Author, Card, CheckIn, CheckInCard, CheckInKind, DailyTarget, Meal, Message, Repeats, Slot, Status, User, WeighIn,
};
use crate::today::{Today, round_to_ten};
use crate::{onboarding, weekly_review};

/// The most Check-ins a Member gets in one Day.
pub const MOST_PER_DAY: u64 = 3;

/// A Check-in this late was missed, say while the scheduler was down: it skips to its next time instead.
const MISSED_AFTER_MINUTES: i64 = 30;

/// The first moment after `after` when the clock shows `time` in the Member's time zone, on `weekday` if given
/// (Monday is 1).
pub fn next_after(
    time: civil::Time,
    weekday: Option<i64>,
    after: Timestamp,
    time_zone: &str,
) -> laravel::Result<Timestamp> {
    let mut date = after.in_tz(time_zone)?.date();
    loop {
        let at = date.to_datetime(time).in_tz(time_zone)?.timestamp();
        let on_weekday = weekday.is_none_or(|weekday| i64::from(date.weekday().to_monday_one_offset()) == weekday);
        if on_weekday && at > after {
            return Ok(at);
        }
        date = date.tomorrow()?;
    }
}

/// Whether `at` falls in the Member's quiet hours. The window may run past midnight.
pub fn is_quiet(at: Timestamp, member: &User) -> laravel::Result<bool> {
    let time = at.in_tz(&member.time_zone)?.time();
    let (from, until) = (member.quiet_from, member.quiet_until);

    Ok(if from <= until {
        time >= from && time < until
    } else {
        time >= from || time < until
    })
}

/// Runs every minute from the schedule: gives Members any built-in Check-ins they lack, then posts what is due.
pub async fn post_due() -> laravel::Result<()> {
    add_built_ins_for_new_members().await?;

    let now = laravel::now().timestamp();
    let due = CheckIn::query()
        .filter(CheckIn::enabled.eq(true))
        .filter(CheckIn::confirmed.eq(true))
        .filter(CheckIn::due_at.le(now))
        .order_by(CheckIn::due_at.asc())
        .order_by(CheckIn::id.asc())
        .get()
        .await?;

    for check_in in due {
        let member = User::find_or_fail(check_in.user_id).await?;
        run(check_in, &member, now).await?;
    }

    Ok(())
}

/// Built-ins only turn off, never go away, so a Member without all of them is new or predates one.
async fn add_built_ins_for_new_members() -> laravel::Result<()> {
    let built_ins: Vec<(i64, CheckInKind)> = CheckIn::query()
        .filter(CheckIn::kind.ne(CheckInKind::Reminder))
        .get()
        .await?
        .into_iter()
        .map(|check_in| (check_in.user_id, check_in.kind))
        .collect();

    for member in User::query().get().await? {
        let has_all = CheckInKind::BUILT_IN
            .iter()
            .all(|kind| built_ins.contains(&(member.id, *kind)));
        if !has_all && onboarding::next_step(member.id).await?.is_none() {
            CheckIn::add_built_ins(&member).await?;
        }
    }

    Ok(())
}

async fn run(mut check_in: CheckIn, member: &User, now: Timestamp) -> laravel::Result<()> {
    let missed = check_in.due_at.plus(MISSED_AFTER_MINUTES.minutes()) < now;
    if !missed && is_quiet(now, member)? {
        let quiet_ends = next_after(member.quiet_until, None, now, &member.time_zone)?;
        update!(check_in { due_at: quiet_ends }).await?;
        return Ok(());
    }

    let capped = posted_this_day(member, now).await? >= MOST_PER_DAY;
    if !missed && !capped && is_needed(&check_in, member, now).await? {
        post(&check_in, member).await?;
        if check_in.repeats == Repeats::Once {
            check_in.delete().await?;
            return Ok(());
        }
    }

    // A one-time Check-in that was missed or held back by the cap tries again at the same time tomorrow.
    let next = match check_in.repeats {
        Repeats::Once => next_after(check_in.time, None, now, &member.time_zone)?,
        Repeats::Daily | Repeats::Weekly => check_in.next_after(now, &member.time_zone)?,
    };
    update!(check_in { due_at: next }).await?;

    Ok(())
}

/// Check-ins are the only agent messages that answer nothing.
async fn posted_this_day(member: &User, now: Timestamp) -> laravel::Result<u64> {
    let day_started = day::starts_at(day::of(now, &member.time_zone)?, &member.time_zone)?;

    Message::query()
        .filter(Message::user_id.eq(member.id))
        .filter(Message::author.eq(Author::Agent))
        .filter(Message::reply_to_id.is_null())
        .filter(Message::created_at.ge(day_started))
        .count()
        .await
}

/// The Weigh-in reminder stays quiet once the Member has weighed in this Day, the Lunch nudge once they logged
/// lunch, and the afternoon check while they are on pace.
async fn is_needed(check_in: &CheckIn, member: &User, now: Timestamp) -> laravel::Result<bool> {
    match check_in.kind {
        CheckInKind::WeighIn => {
            let Some(latest) = WeighIn::latest_of(member.id).await? else {
                return Ok(true);
            };
            Ok(day::of(latest.weighed_at, &member.time_zone)? != day::of(now, &member.time_zone)?)
        }
        CheckInKind::Lunch => {
            let today = day::of(now, &member.time_zone)?;
            let had_lunch = Meal::query()
                .filter(Meal::user_id.eq(member.id))
                .filter(Meal::day.eq(today))
                .filter(Meal::slot.eq(Slot::Lunch))
                .exists()
                .await?;
            Ok(!had_lunch)
        }
        CheckInKind::Pace => Ok(Today::of(member).await?.pace_at(now, &member.time_zone)?.is_behind()),
        CheckInKind::Evening | CheckInKind::Reminder | CheckInKind::WeeklyReview => Ok(true),
    }
}

async fn post(check_in: &CheckIn, member: &User) -> laravel::Result<()> {
    if check_in.kind == CheckInKind::WeeklyReview {
        return weekly_review::post(member).await;
    }
    supersede_unanswered(check_in, member.id).await?;

    let card = CheckInCard {
        check_in_id: check_in.id,
        kind: check_in.kind,
        kicker: format!("{} · {}", check_in.kind.title(), check_in.clock()),
        superseded: false,
    };
    let message = create!(Message {
        user_id: member.id,
        author: Author::Agent,
        text: text_of(check_in, member).await?,
        status: Status::Done,
        cards: (Json(vec![Card::CheckIn(card)])),
    })
    .await?;

    live::updated(member.id, message.id).await
}

async fn text_of(check_in: &CheckIn, member: &User) -> laravel::Result<String> {
    Ok(match check_in.kind {
        CheckInKind::WeighIn => "Morning! Step on the scale before breakfast and send me the number.".into(),
        CheckInKind::Lunch => "Lunch time. What did you eat? A few words or a photo of the plate is enough.".into(),
        CheckInKind::Evening => match DailyTarget::current(member.id).await? {
            Some(target) => format!(
                "Anything you ate today that you haven't told me yet? \
                 Your Daily Target is {} kcal and {} g protein.",
                thousands(target.calories),
                target.protein_g
            ),
            None => "Anything you ate today that you haven't told me yet?".into(),
        },
        CheckInKind::Reminder | CheckInKind::WeeklyReview => check_in.text.clone().unwrap_or_default(),
        CheckInKind::Pace => {
            let now = laravel::now().timestamp();
            let today = Today::of(member).await?;
            let pace = today.pace_at(now, &member.time_zone)?;
            let clock = day::clock(now, &member.time_zone)?;
            if pace.kcal_behind > 0 {
                format!(
                    "Afternoon check. You're at {} kcal, about {} behind pace for {clock}.",
                    thousands(today.kcal.eaten),
                    thousands(round_to_ten(pace.kcal_behind))
                )
            } else {
                format!(
                    "Afternoon check. You're at {} g protein, about {} g behind pace for {clock}.",
                    today.protein.eaten, pace.protein_behind
                )
            }
        }
    })
}

/// Marks the last Check-in of the same kind replaced when the Member hasn't written since it posted.
async fn supersede_unanswered(check_in: &CheckIn, member_id: i64) -> laravel::Result<()> {
    let recent = Message::query()
        .filter(Message::user_id.eq(member_id))
        .filter(Message::author.eq(Author::Agent))
        .filter(Message::reply_to_id.is_null())
        .order_by(Message::id.desc())
        .limit(10)
        .get()
        .await?;
    let Some(mut previous) = recent.into_iter().find(|message| same_kind(message, check_in)) else {
        return Ok(());
    };

    let answered = Message::query()
        .filter(Message::user_id.eq(member_id))
        .filter(Message::author.eq(Author::Member))
        .filter(Message::id.gt(previous.id))
        .exists()
        .await?;
    if answered {
        return Ok(());
    }

    let mut cards = previous.cards.0.clone();
    for card in &mut cards {
        if let Card::CheckIn(card) = card {
            card.superseded = true;
        }
    }
    update!(previous { cards: Json(cards) }).await
}

fn same_kind(message: &Message, check_in: &CheckIn) -> bool {
    message.cards.iter().any(|card| match card {
        Card::CheckIn(card) if !card.superseded => match check_in.kind {
            CheckInKind::Reminder => card.check_in_id == check_in.id,
            kind => card.kind == kind,
        },
        _ => false,
    })
}

fn thousands(value: i64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HCM: &str = "Asia/Ho_Chi_Minh";

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn the_next_time_is_in_the_members_time_zone() {
        let seven = civil::time(7, 0, 0, 0);

        // 06:00 in Ho Chi Minh City is 23:00 UTC the day before...
        assert_eq!(
            next_after(seven, None, at("2026-12-02T23:00:00Z"), HCM).unwrap(),
            at("2026-12-03T00:00:00Z")
        );
        assert_eq!(
            next_after(seven, None, at("2026-12-03T00:00:00Z"), HCM).unwrap(),
            at("2026-12-04T00:00:00Z")
        );
        // Thursday 3 Dec to the next Monday...
        assert_eq!(
            next_after(seven, Some(1), at("2026-12-03T00:00:00Z"), HCM).unwrap(),
            at("2026-12-07T00:00:00Z")
        );
    }

    #[test]
    fn calories_read_with_thousands() {
        assert_eq!(thousands(2800), "2,800");
        assert_eq!(thousands(950), "950");
        assert_eq!(thousands(12000), "12,000");
    }
}

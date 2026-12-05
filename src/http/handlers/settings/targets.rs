use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::models::{CheckIn, CheckInKind, Repeats, ShownTarget, User};

/// Settings, Targets and check-ins: the Daily Target and whether the Weekly Review may suggest a new one, each Check-in's toggle
/// and time, and the quiet hours they keep to.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Targets and check-ins"));
    CheckIn::add_built_ins(&member).await?;

    let check_ins = CheckIn::of(member.id)
        .await?
        .iter()
        .map(|check_in| Row::of(check_in, &member.time_zone))
        .collect::<laravel::Result<Vec<_>>>()?;
    let timing = Timing {
        time_zone: member.time_zone.clone(),
        quiet_from: member.quiet_from.strftime("%H:%M").to_string(),
        quiet_until: member.quiet_until.strftime("%H:%M").to_string(),
    };

    let target = ShownTarget::of(member.id).await?;
    let suggests_targets = member.suggests_targets;
    let review_day = member.week_starts.review_day();

    Ok(inertia::render(
        "settings/Targets",
        props! { check_ins, timing, target, suggests_targets, review_day },
    ))
}

#[derive(Serialize)]
struct Row {
    id: i64,
    kind: CheckInKind,
    title: String,
    description: String,
    time: String,
    enabled: bool,
}

impl Row {
    fn of(check_in: &CheckIn, time_zone: &str) -> laravel::Result<Self> {
        let (title, description) = match check_in.kind {
            CheckInKind::WeighIn => (
                check_in.kind.title().to_owned(),
                "A short note to weigh in before breakfast.".to_owned(),
            ),
            CheckInKind::Lunch => (
                check_in.kind.title().to_owned(),
                "If no lunch is logged by then, it asks what you ate.".to_owned(),
            ),
            CheckInKind::Pace => (
                check_in.kind.title().to_owned(),
                "Only when you're behind pace for the day, with snack ideas a tap away.".to_owned(),
            ),
            CheckInKind::Evening => (
                check_in.kind.title().to_owned(),
                "What's left for the day, and anything you ate that you haven't logged.".to_owned(),
            ),
            CheckInKind::WeeklyReview => (
                check_in.kind.title().to_owned(),
                "Your week in numbers and whether the Daily Target should change.".to_owned(),
            ),
            CheckInKind::Reminder => (
                check_in.text.clone().unwrap_or_default(),
                match check_in.repeats {
                    Repeats::Daily => "Every day".to_owned(),
                    Repeats::Weekly => check_in.due_at.in_tz(time_zone)?.strftime("Every %A").to_string(),
                    Repeats::Once => check_in
                        .due_at
                        .in_tz(time_zone)?
                        .strftime("Once, %a %-d %b")
                        .to_string(),
                },
            ),
        };

        Ok(Self {
            id: check_in.id,
            kind: check_in.kind,
            title,
            description,
            time: check_in.clock(),
            enabled: check_in.enabled,
        })
    }
}

#[derive(Serialize)]
struct Timing {
    time_zone: String,
    quiet_from: String,
    quiet_until: String,
}

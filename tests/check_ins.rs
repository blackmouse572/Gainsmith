mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, ToolCall};
use app::check_ins::post_due;
use app::models::{Author, Card, CheckIn, CheckInKind, Meal, Message, Repeats, Slot, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

use support::onboarded_member;

/// Ho Chi Minh City is UTC+7, so 07:00 there on Tuesday 5 Jan 2027 is midnight UTC.
fn local(day: i8, hour: i8, minute: i8) -> Timestamp {
    civil::date(2027, 1, day)
        .at(hour, minute, 0, 0)
        .in_tz("Asia/Ho_Chi_Minh")
        .unwrap()
        .timestamp()
}

/// Moves the clock and runs the engine, as the every-minute schedule does.
async fn at(app: &Application, time: Timestamp) -> laravel::Result<()> {
    app.travel_to(time);
    post_due().await
}

async fn check_in_messages(member: &User) -> laravel::Result<Vec<Message>> {
    Message::query()
        .filter(Message::user_id.eq(member.id))
        .filter(Message::author.eq(Author::Agent))
        .filter(Message::reply_to_id.is_null())
        .order_by(Message::id.asc())
        .get()
        .await
}

fn kicker(message: &Message) -> String {
    match &message.cards[0] {
        Card::CheckIn(card) => card.kicker.clone(),
        other => panic!("expected a Check-in Card, got {other:?}"),
    }
}

async fn built_in(member: &User, kind: CheckInKind) -> laravel::Result<CheckIn> {
    Ok(CheckIn::query()
        .filter(CheckIn::user_id.eq(member.id))
        .filter(CheckIn::kind.eq(kind))
        .first()
        .await?
        .expect("built-in Check-in"))
}

async fn reminder(member: &User, text: &str, time: civil::Time, due_at: Timestamp) -> laravel::Result<CheckIn> {
    create!(CheckIn {
        user_id: member.id,
        kind: CheckInKind::Reminder,
        text: Some(text.to_owned()),
        time,
        repeats: Repeats::Once,
        weekday: None::<i64>,
        enabled: true,
        confirmed: true,
        due_at,
        message_id: None::<i64>,
    })
    .await
}

fn fake_ai(app: &Application, ai: FakeAi) {
    app.swap_as(Arc::new(ai) as Arc<dyn AiClient>);
}

fn schedules(arguments: serde_json::Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "schedule_check_in".into(),
            arguments,
        }],
        ..Generated::default()
    }
}

async fn send(app: &Application, member: &User, text: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", text)])
        .await
        .assert_redirect_to("/");
}

async fn reply_to(text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

#[laravel::test]
async fn built_in_check_ins_fire_at_their_times_in_the_members_time_zone(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    at(&app, local(5, 5, 0)).await?;
    assert!(check_in_messages(&member).await?.is_empty());

    at(&app, local(5, 7, 0)).await?;
    let posted = check_in_messages(&member).await?;
    assert_eq!(posted.len(), 1);
    assert_eq!(kicker(&posted[0]), "Weigh-in reminder · 07:00");
    assert!(
        posted[0].text.contains("weigh in") || posted[0].text.contains("scale"),
        "{}",
        posted[0].text
    );

    at(&app, local(5, 21, 29)).await?;
    assert_eq!(check_in_messages(&member).await?.len(), 1);

    at(&app, local(5, 21, 30)).await?;
    let posted = check_in_messages(&member).await?;
    assert_eq!(posted.len(), 2);
    assert_eq!(kicker(&posted[1]), "Evening check-in · 21:30");
    assert!(
        posted[1].text.contains("2,800 kcal and 110 g protein"),
        "{}",
        posted[1].text
    );

    Ok(())
}

#[laravel::test]
async fn the_weigh_in_reminder_stays_quiet_once_the_member_weighed_in(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;

    app.travel_to(local(5, 6, 40));
    send(&app, &member, "61.9").await;
    at(&app, local(5, 7, 0)).await?;

    assert!(check_in_messages(&member).await?.is_empty());
    assert_eq!(built_in(&member, CheckInKind::WeighIn).await?.due_at, local(6, 7, 0));

    Ok(())
}

#[laravel::test]
async fn check_ins_wait_out_quiet_hours(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    let evening = built_in(&member, CheckInKind::Evening).await?;
    app.put(format!("/check-ins/{}", evening.id))
        .acting_as(&member)
        .from("/settings/targets")
        .form([("enabled", "true"), ("time", "23:00")])
        .await
        .assert_redirect_to("/settings/targets");
    at(&app, local(5, 7, 0)).await?;
    assert_eq!(check_in_messages(&member).await?.len(), 1);

    at(&app, local(5, 23, 0)).await?;
    assert_eq!(check_in_messages(&member).await?.len(), 1, "22:00–07:00 is quiet");
    assert_eq!(built_in(&member, CheckInKind::Evening).await?.due_at, local(6, 7, 0));

    at(&app, local(6, 7, 0)).await?;
    let posted = check_in_messages(&member).await?;
    assert_eq!(posted.len(), 3);
    let kickers: Vec<String> = posted.iter().map(kicker).collect();
    assert!(kickers.contains(&"Evening check-in · 23:00".to_owned()), "{kickers:?}");
    assert_eq!(built_in(&member, CheckInKind::Evening).await?.due_at, local(6, 23, 0));

    Ok(())
}

#[laravel::test]
async fn no_more_than_three_check_ins_post_in_a_day(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    let nine = civil::time(9, 0, 0, 0);
    for text in ["Creatine", "Stretch", "Drink water", "Call your PT"] {
        reminder(&member, text, nine, local(5, 9, 0)).await?;
    }

    at(&app, local(5, 7, 0)).await?;
    at(&app, local(5, 9, 0)).await?;
    at(&app, local(5, 21, 30)).await?;

    assert_eq!(check_in_messages(&member).await?.len(), 3);
    let waiting = CheckIn::query()
        .filter(CheckIn::user_id.eq(member.id))
        .filter(CheckIn::kind.eq(CheckInKind::Reminder))
        .get()
        .await?;
    assert_eq!(waiting.len(), 2, "two reminders didn't fit");
    assert!(waiting.iter().all(|check_in| check_in.due_at == local(6, 9, 0)));
    assert_eq!(built_in(&member, CheckInKind::Evening).await?.due_at, local(6, 21, 30));

    // The next Day starts at 4:00 with room for three again...
    at(&app, local(6, 9, 0)).await?;
    assert_eq!(check_in_messages(&member).await?.len(), 5);

    Ok(())
}

#[laravel::test]
async fn a_missed_check_in_is_replaced_not_queued(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    at(&app, local(5, 7, 0)).await?;

    // Tuesday's reminder went unanswered, so Wednesday's replaces it in the Thread...
    at(&app, local(6, 7, 0)).await?;
    let posted = check_in_messages(&member).await?;
    assert_eq!(posted.len(), 2);
    let Card::CheckIn(first) = &posted[0].cards[0] else {
        panic!("expected a Check-in Card");
    };
    assert!(first.superseded);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("messages", 1)
        .equals("messages.0.cards.0.type", "check_in")
        .equals("messages.0.cards.0.kicker", "Weigh-in reminder · 07:00");

    // ...and when the scheduler was down past Thursday's 07:00, nothing posts late; the next one is Friday's.
    at(&app, local(8, 9, 0)).await?;
    assert_eq!(check_in_messages(&member).await?.len(), 2);
    assert_eq!(built_in(&member, CheckInKind::WeighIn).await?.due_at, local(9, 7, 0));
    assert_eq!(built_in(&member, CheckInKind::Evening).await?.due_at, local(8, 21, 30));

    Ok(())
}

#[laravel::test]
async fn an_answered_check_in_stays_when_the_next_one_posts(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    at(&app, local(5, 7, 0)).await?;
    app.travel_to(local(5, 7, 5));
    send(&app, &member, "61.9").await;

    at(&app, local(6, 7, 0)).await?;

    let posted = check_in_messages(&member).await?;
    assert_eq!(posted.len(), 2);
    let Card::CheckIn(first) = &posted[0].cards[0] else {
        panic!("expected a Check-in Card");
    };
    assert!(!first.superseded);

    Ok(())
}

#[laravel::test]
async fn turning_a_check_in_off_in_settings_stops_it(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    let weigh_in = built_in(&member, CheckInKind::WeighIn).await?;

    app.put(format!("/check-ins/{}", weigh_in.id))
        .acting_as(&member)
        .from("/settings/targets")
        .form([("time", "07:00")])
        .await
        .assert_redirect_to("/settings/targets");
    at(&app, local(5, 7, 0)).await?;
    at(&app, local(6, 7, 0)).await?;

    assert!(check_in_messages(&member).await?.is_empty());
    assert!(!built_in(&member, CheckInKind::WeighIn).await?.enabled);

    Ok(())
}

#[laravel::test]
async fn a_one_time_follow_up_is_scheduled_without_asking(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new().decides("check_in", 0.9).replies(schedules(json!({
            "text": "How's the knee today?",
            "time": "09:00",
            "repeats": "once"
        }))),
    );
    let member = onboarded_member().await?;
    app.travel_to(local(5, 19, 0));

    send(&app, &member, "my knee hurt after squats").await;

    let reply = reply_to("my knee hurt after squats").await?;
    assert_eq!(reply.text, "I'll check in tomorrow at 09:00.");
    assert!(reply.cards.is_empty());
    let follow_up = CheckIn::first_where(CheckIn::kind.eq(CheckInKind::Reminder))
        .await?
        .expect("follow-up");
    assert!(follow_up.confirmed);
    assert_eq!(follow_up.due_at, local(6, 9, 0));

    at(&app, local(6, 9, 0)).await?;
    let posted = check_in_messages(&member).await?;
    let follow_ups: Vec<&Message> = posted
        .iter()
        .filter(|message| message.text == "How's the knee today?")
        .collect();
    assert_eq!(follow_ups.len(), 1);
    assert_eq!(kicker(follow_ups[0]), "Reminder · 09:00");
    assert!(
        CheckIn::find(follow_up.id).await?.is_none(),
        "a one-time Check-in is done once posted"
    );

    Ok(())
}

#[laravel::test]
async fn a_repeating_reminder_waits_for_confirm(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new().decides("check_in", 0.9).replies(schedules(json!({
            "text": "Time for your creatine.",
            "time": "21:00",
            "repeats": "daily"
        }))),
    );
    let member = onboarded_member().await?;
    app.travel_to(local(5, 12, 0));
    send(&app, &member, "remind me to take creatine every night at 9").await;

    let reply = reply_to("remind me to take creatine every night at 9").await?;
    let Card::Confirm(card) = &reply.cards[0] else {
        panic!("expected a Confirm Card, got {:?}", reply.cards);
    };
    assert_eq!(card.title, "Remind you every day at 21:00?");
    let reminder = CheckIn::find_or_fail(card.check_in_id).await?;
    assert!(!reminder.confirmed);

    at(&app, local(5, 21, 0)).await?;
    assert!(
        !check_in_messages(&member)
            .await?
            .iter()
            .any(|message| message.text == "Time for your creatine.")
    );
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "confirm")
        .equals("messages.1.cards.0.state", "pending");

    app.post(format!("/check-ins/{}/confirmation", reminder.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");
    assert!(CheckIn::find_or_fail(reminder.id).await?.confirmed);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.state", "confirmed");

    at(&app, local(6, 21, 0)).await?;
    assert!(
        check_in_messages(&member)
            .await?
            .iter()
            .any(|message| message.text == "Time for your creatine.")
    );

    Ok(())
}

#[laravel::test]
async fn cancel_on_a_confirm_card_drops_the_reminder(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new().decides("check_in", 0.9).replies(schedules(json!({
            "text": "Measure your waist.",
            "time": "07:30",
            "repeats": "weekly"
        }))),
    );
    let member = onboarded_member().await?;
    app.travel_to(local(5, 12, 0));
    send(&app, &member, "every week remind me to measure my waist").await;
    let Card::Confirm(card) = reply_to("every week remind me to measure my waist").await?.cards[0].clone() else {
        panic!("expected a Confirm Card");
    };
    assert_eq!(card.title, "Remind you every Wednesday at 07:30?");

    app.delete(format!("/check-ins/{}", card.check_in_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert!(CheckIn::find(card.check_in_id).await?.is_none());
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.state", "cancelled");

    Ok(())
}

#[laravel::test]
async fn settings_list_check_ins_and_quiet_hours(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.get("/settings/targets")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Targets")
        .has_count("check_ins", 5)
        .equals("check_ins.0.title", "Weigh-in reminder")
        .equals("check_ins.0.time", "07:00")
        .equals("check_ins.0.enabled", true)
        .equals("check_ins.1.title", "Lunch nudge")
        .equals("check_ins.1.time", "13:30")
        .equals("check_ins.2.title", "Afternoon check")
        .equals("check_ins.2.time", "15:00")
        .equals("check_ins.3.title", "Weekly Review")
        .equals("check_ins.3.time", "20:00")
        .equals("check_ins.4.title", "Evening check-in")
        .equals("check_ins.4.time", "21:30")
        .equals("timing.quiet_from", "22:00")
        .equals("timing.quiet_until", "07:00")
        .equals("timing.time_zone", "Asia/Ho_Chi_Minh");

    app.put("/settings/quiet-hours")
        .acting_as(&member)
        .from("/settings/targets")
        .form([("quiet_from", "22:30"), ("quiet_until", "06:30")])
        .await
        .assert_redirect_to("/settings/targets");
    let member = User::find_or_fail(member.id).await?;
    assert_eq!(member.quiet_from, civil::time(22, 30, 0, 0));
    assert_eq!(member.quiet_until, civil::time(6, 30, 0, 0));

    app.put("/settings/quiet-hours")
        .acting_as(&member)
        .from("/settings/targets")
        .form([("quiet_from", "late"), ("quiet_until", "06:30")])
        .await
        .assert_invalid(&["quiet_from"]);

    Ok(())
}

#[laravel::test]
async fn another_members_check_ins_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let other = onboarded_member().await?;
    CheckIn::add_built_ins(&other).await?;
    let theirs = built_in(&other, CheckInKind::WeighIn).await?;

    app.put(format!("/check-ins/{}", theirs.id))
        .acting_as(&member)
        .form([("time", "07:00")])
        .await
        .assert_not_found();
    app.post(format!("/check-ins/{}/confirmation", theirs.id))
        .acting_as(&member)
        .await
        .assert_not_found();
    assert!(built_in(&other, CheckInKind::WeighIn).await?.enabled);

    // A built-in only turns off; it can't be deleted.
    app.delete(format!("/check-ins/{}", theirs.id))
        .acting_as(&other)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_lunch_nudge_asks_only_when_no_lunch_is_logged(app: Application) -> laravel::Result<()> {
    let hungry = onboarded_member().await?;
    let fed = onboarded_member().await?;
    at(&app, local(5, 5, 0)).await?;
    create!(Meal {
        user_id: fed.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: local(5, 12, 15),
        day: civil::date(2027, 1, 5),
    })
    .await?;

    at(&app, local(5, 13, 30)).await?;

    let posted = check_in_messages(&hungry).await?;
    assert_eq!(posted.len(), 1);
    assert_eq!(kicker(&posted[0]), "Lunch nudge · 13:30");
    assert!(posted[0].text.contains("What did you eat?"), "{}", posted[0].text);
    assert!(check_in_messages(&fed).await?.is_empty());
    assert_eq!(built_in(&fed, CheckInKind::Lunch).await?.due_at, local(6, 13, 30));

    Ok(())
}

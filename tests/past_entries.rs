//! Logging for an earlier time from the composer or in words, and moving a logged Entry to another time.

mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, ToolCall};
use app::models::{Action, Activity, Meal, Message, Slot, User, WeighIn};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use support::onboarded_member;

/// 10:00 on Saturday 5 December in Ho Chi Minh City (UTC+7).
const NOW: &str = "2026-12-05T03:00:00Z";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

fn calls(name: &str, arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: name.into(),
            arguments,
        }],
        ..Generated::default()
    }
}

async fn member(app: &Application) -> laravel::Result<User> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let member = onboarded_member().await?;

    User::find_or_fail(member.id).await
}

async fn send(app: &Application, member: &User, form: &[(&str, &str)]) -> TestResponse {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(form.to_vec())
        .await
}

async fn reply_to(text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

async fn weigh_in_of(member: &User, weight_kg: f64) -> laravel::Result<WeighIn> {
    Ok(WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .filter(WeighIn::weight_kg.eq(weight_kg))
        .first()
        .await?
        .expect("a Weigh-in"))
}

async fn latest_activity(member: &User) -> laravel::Result<Activity> {
    Ok(Activity::query()
        .filter(Activity::user_id.eq(member.id))
        .order_by(Activity::id.desc())
        .first()
        .await?
        .expect("an Activity item"))
}

#[laravel::test]
async fn a_message_logs_for_the_time_the_member_picked(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member(&app).await?;

    send(&app, &member, &[("text", "61.8"), ("logged_at", "2026-12-04T07:30")])
        .await
        .assert_redirect_to("/");

    let weigh_in = weigh_in_of(&member, 61.8).await?;
    assert_eq!(weigh_in.weighed_at, "2026-12-04T00:30:00Z".parse::<Timestamp>()?);
    assert_eq!(
        reply_to("61.8").await?.text,
        "Logged 61.8 kg. That's +3.3 kg this week. It counts for yesterday."
    );

    Ok(())
}

#[laravel::test]
async fn a_picked_time_must_be_past_and_within_thirty_days(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member(&app).await?;

    send(&app, &member, &[("text", "61.8"), ("logged_at", "2026-11-01T07:30")])
        .await
        .assert_redirect_back_with_errors(&["logged_at"]);
    send(&app, &member, &[("text", "61.8"), ("logged_at", "2026-12-05T11:00")])
        .await
        .assert_redirect_back_with_errors(&["logged_at"]);
    send(&app, &member, &[("text", "61.8"), ("logged_at", "yesterday")])
        .await
        .assert_redirect_back_with_errors(&["logged_at"]);

    assert!(Message::first_where(Message::text.eq("61.8")).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_meal_lands_at_the_time_the_member_names(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(calls(
                "log_meal",
                json!({
                    "slot": "breakfast",
                    "days_ago": 1,
                    "time": "07:15",
                    "items": [{ "name": "Phở bò", "amount": "1 bowl", "calories": 450, "protein_g": 28 }]
                }),
            )),
    );
    let member = member(&app).await?;

    send(&app, &member, &[("text", "hôm qua ăn phở lúc 7h15")])
        .await
        .assert_redirect_to("/");

    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    assert_eq!(meal.eaten_at, "2026-12-04T00:15:00Z".parse::<Timestamp>()?);
    assert_eq!(meal.day, civil::date(2026, 12, 4));
    assert_eq!(meal.slot, Slot::Breakfast);

    Ok(())
}

#[laravel::test]
async fn change_time_moves_an_entry_and_undo_puts_it_back(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member(&app).await?;
    send(&app, &member, &[("text", "61.8")]).await.assert_redirect_to("/");
    let logged = latest_activity(&member).await?;

    app.put(format!("/activity/{}/time", logged.id))
        .acting_as(&member)
        .from("/")
        .form([("at", "2026-12-04T21:00")])
        .await
        .assert_redirect_to("/");

    let weigh_in = weigh_in_of(&member, 61.8).await?;
    assert_eq!(weigh_in.weighed_at, "2026-12-04T14:00:00Z".parse::<Timestamp>()?);
    let moved = latest_activity(&member).await?;
    assert_eq!(moved.action, Action::Changed);
    assert_eq!(moved.summary, "Moved the Weigh-in to yesterday 21:00");

    app.post(format!("/activity/{}/undo", moved.id))
        .acting_as(&member)
        .from("/activity")
        .await
        .assert_redirect_to("/activity");

    let weigh_in = weigh_in_of(&member, 61.8).await?;
    assert_eq!(weigh_in.weighed_at, NOW.parse::<Timestamp>()?);

    Ok(())
}

#[laravel::test]
async fn a_meal_moved_to_another_day_counts_there_in_its_new_slot(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(calls(
                "log_meal",
                json!({ "items": [{ "name": "Cơm gà", "amount": "1 plate", "calories": 650, "protein_g": 35 }] }),
            )),
    );
    let member = member(&app).await?;
    send(&app, &member, &[("text", "cơm gà")]).await.assert_redirect_to("/");
    let logged = latest_activity(&member).await?;

    app.put(format!("/activity/{}/time", logged.id))
        .acting_as(&member)
        .from("/")
        .form([("at", "2026-12-04T19:00")])
        .await
        .assert_redirect_to("/");

    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    assert_eq!(meal.day, civil::date(2026, 12, 4));
    assert_eq!(meal.slot, Slot::Dinner);

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.time", "Fri 4 Dec · 19:00")
        .equals("messages.1.cards.0.at", "2026-12-04T19:00");

    Ok(())
}

#[laravel::test]
async fn only_the_members_own_entries_move(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member(&app).await?;
    send(&app, &member, &[("text", "61.8")]).await.assert_redirect_to("/");
    let logged = latest_activity(&member).await?;
    let someone_else = onboarded_member().await?;

    app.put(format!("/activity/{}/time", logged.id))
        .acting_as(&someone_else)
        .from("/")
        .form([("at", "2026-12-04T21:00")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_correction_in_words_moves_the_entry(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member(&app).await?;
    send(&app, &member, &[("text", "61.8")]).await.assert_redirect_to("/");
    let weigh_in = weigh_in_of(&member, 61.8).await?;

    fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.93)
            .decides("nothing", 0.9)
            .replies(calls(
                "change_time",
                json!({ "entry": "weigh_in", "id": weigh_in.id, "days_ago": 1, "time": "06:45" }),
            )),
    );
    let text = "I weighed that yesterday at 6:45 actually";
    send(&app, &member, &[("text", text)]).await.assert_redirect_to("/");

    let weigh_in = weigh_in_of(&member, 61.8).await?;
    assert_eq!(weigh_in.weighed_at, "2026-12-03T23:45:00Z".parse::<Timestamp>()?);
    assert_eq!(
        reply_to(text).await?.text,
        "Done: moved the Weigh-in to yesterday 06:45. You can undo it from Activity."
    );

    Ok(())
}

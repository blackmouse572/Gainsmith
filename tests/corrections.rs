mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall, Usage};
use app::models::{
    Action, Activity, AiUsage, Card, Exercise, FoodItem, Meal, Memory, Message, Subject, User, WeighIn, Workout,
    WorkoutSet,
};
use laravel::testing::prelude::*;
use laravel::time::{Dates, civil};
use serde_json::{Value, json};

use support::onboarded_member;

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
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

fn reads_lunch(days_ago: i64) -> Generated {
    calls(
        "log_meal",
        json!({
            "slot": "lunch",
            "days_ago": days_ago,
            "items": [
                { "name": "Cơm tấm sườn", "amount": "1 plate", "calories": 670, "protein_g": 28 },
                { "name": "Trứng ốp la", "amount": "1 egg", "calories": 90, "protein_g": 6.2 }
            ]
        }),
    )
}

/// Two sets of bench and three of curls as one Workout, on Exercises the Member has, so read without a model.
async fn log_push_day(app: &Application, member: &User) -> laravel::Result<Workout> {
    Exercise::create_named(member.id, "bench").await?;
    Exercise::create_named(member.id, "curls").await?;
    fake_ai(app, FakeAi::new());
    send(app, member, "bench 80x8, 80x7\ncurls 12x10x3").await;

    Ok(Workout::first_where(Workout::user_id.eq(member.id))
        .await?
        .expect("a Workout"))
}

async fn sets_of(workout: &Workout) -> laravel::Result<Vec<(String, Option<f64>, Option<i64>)>> {
    let mut named = Vec::new();
    for set in WorkoutSet::query()
        .filter(WorkoutSet::workout_id.eq(workout.id))
        .order_by(WorkoutSet::position.asc())
        .get()
        .await?
    {
        named.push((
            Exercise::find_or_fail(set.exercise_id).await?.name,
            set.weight_kg,
            set.reps,
        ));
    }

    Ok(named)
}

async fn set_id(workout: &Workout, position: i64) -> laravel::Result<i64> {
    Ok(WorkoutSet::query()
        .filter(WorkoutSet::workout_id.eq(workout.id))
        .filter(WorkoutSet::position.eq(position))
        .first()
        .await?
        .expect("set")
        .id)
}

async fn latest_activity(member: &User) -> laravel::Result<Activity> {
    Ok(Activity::query()
        .filter(Activity::user_id.eq(member.id))
        .order_by(Activity::id.desc())
        .first()
        .await?
        .expect("an Activity item"))
}

fn today(member: &User) -> civil::Date {
    laravel::now()
        .timestamp()
        .in_tz(&member.time_zone)
        .unwrap()
        .minus(4.hours())
        .date()
}

#[laravel::test]
async fn a_plain_word_correction_changes_the_right_set(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let workout = log_push_day(&app, &member).await?;
    let bench_second = set_id(&workout, 2).await?;
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .replies(calls("change_set", json!({ "set_id": bench_second, "reps": 6 }))),
    );

    send(&app, &member, "that last bench set was 6 not 7").await;

    assert_eq!(sets_of(&workout).await?[1], ("Bench".into(), Some(80.0), Some(6)));
    let generation = ai.generations().pop().expect("the main model read the correction");
    assert!(
        generation
            .system
            .contains(&format!("set {bench_second}: Bench 80 kg × 7"))
    );

    let reply = reply_to("that last bench set was 6 not 7").await?;
    assert_eq!(
        reply.text,
        "Done: changed a Bench set to 80 kg × 6 (was 80 kg × 7). You can undo it from Activity."
    );
    let change = latest_activity(&member).await?;
    assert_eq!(change.action, Action::Changed);
    assert_eq!(change.subject_type, Subject::Workout);
    assert_eq!(change.subject_id, workout.id);
    assert_eq!(
        change.message_id,
        Some(
            Message::first_where(Message::text.eq("that last bench set was 6 not 7"))
                .await?
                .unwrap()
                .id
        )
    );

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.exercises.0.sets.1.reps", 6)
        .equals("messages.1.cards.0.undone", false);

    app.post(format!("/activity/{}/undo", change.id))
        .acting_as(&member)
        .from("/activity")
        .await
        .assert_redirect_to("/activity");

    assert_eq!(sets_of(&workout).await?[1], ("Bench".into(), Some(80.0), Some(7)));
    assert!(Activity::find_or_fail(change.id).await?.is_undone());

    Ok(())
}

#[laravel::test]
async fn delete_the_curls_removes_only_the_curls(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let workout = log_push_day(&app, &member).await?;
    let curls: Vec<i64> = vec![
        set_id(&workout, 3).await?,
        set_id(&workout, 4).await?,
        set_id(&workout, 5).await?,
    ];
    fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .decides("asked", 0.95)
            .replies(calls("remove_sets", json!({ "set_ids": curls }))),
    );

    send(&app, &member, "delete the curls").await;

    let left = sets_of(&workout).await?;
    assert_eq!(left.len(), 2);
    assert!(left.iter().all(|(name, _, _)| name == "Bench"));
    assert_eq!(
        reply_to("delete the curls").await?.text,
        "Done: removed Curls (3 sets) from the Workout. You can undo it from Activity."
    );

    let change = latest_activity(&member).await?;
    assert_eq!(change.action, Action::Changed);
    change.undo().await?;
    assert_eq!(sets_of(&workout).await?.len(), 5);

    Ok(())
}

#[laravel::test]
async fn removing_a_meal_can_be_undone_under_its_own_id(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch(0)),
    );
    let member = onboarded_member().await?;
    send(&app, &member, "lunch: cơm tấm sườn + trứng").await;
    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .decides("asked", 0.95)
            .replies(calls("remove_entry", json!({ "entry": "meal", "id": meal.id }))),
    );

    send(&app, &member, "delete my lunch, I logged it twice").await;

    assert!(Meal::find(meal.id).await?.is_none());
    let reply = reply_to("delete my lunch, I logged it twice").await?;
    assert!(
        reply
            .text
            .starts_with("Done: removed lunch: Cơm tấm sườn, Trứng ốp la.")
    );
    assert!(matches!(reply.cards.first(), Some(Card::Today(_))));
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "meal")
        .equals("messages.1.cards.0.undone", true);

    let removal = latest_activity(&member).await?;
    assert_eq!(removal.action, Action::Removed);
    app.post(format!("/activity/{}/undo", removal.id))
        .acting_as(&member)
        .from("/activity")
        .await
        .assert_redirect_to("/activity");

    let restored = Meal::find(meal.id).await?.expect("the Meal is back");
    assert_eq!(restored.day, meal.day);
    assert_eq!(restored.items().await?.len(), 2);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.undone", false)
        .equals("messages.1.cards.0.items.1.name", "Trứng ốp la");

    Ok(())
}

#[laravel::test]
async fn the_gate_blocks_a_removal_the_member_did_not_ask_for(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch(0)),
    );
    let member = onboarded_member().await?;
    send(&app, &member, "lunch: cơm tấm sườn + trứng").await;
    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .decides("not_asked", 0.92)
            .replies(calls("remove_entry", json!({ "entry": "meal", "id": meal.id }))),
    );

    send(&app, &member, "the egg was 2 eggs").await;

    assert!(Meal::find(meal.id).await?.is_some(), "nothing is removed");
    assert_eq!(meal.items().await?.len(), 2);
    let reply = reply_to("the egg was 2 eggs").await?;
    assert!(
        reply
            .text
            .starts_with("I didn't remove lunch: Cơm tấm sườn, Trứng ốp la, because I'm not sure"),
        "{}",
        reply.text
    );
    assert!(ai.calls().contains(&FakeCall::Decide {
        key: "sk-or-v1-test-key-7f3a".into(),
        model: "typesafe/jev-1.14".into(),
        question: "Did the Member ask for this change?".into(),
    }));
    let latest = latest_activity(&member).await?;
    assert_eq!(latest.action, Action::Added, "no change is recorded");

    Ok(())
}

#[laravel::test]
async fn a_food_item_correction_edits_the_meal_and_records_usage(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch(0)),
    );
    let member = onboarded_member().await?;
    send(&app, &member, "lunch: cơm tấm sườn + trứng").await;
    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    let egg = meal.items().await?[1].id;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .replies(calls(
                "change_food_item",
                json!({ "food_item_id": egg, "amount": "2 eggs", "calories": 180, "protein_g": 12.4 }),
            ))
            .spends(Usage::tokens(900, 40)),
    );

    send(&app, &member, "it was 2 eggs").await;

    let egg = FoodItem::find_or_fail(egg).await?;
    assert_eq!(
        (egg.amount.as_str(), egg.calories, egg.protein_g),
        ("2 eggs", 180, 12.4)
    );
    let message = Message::first_where(Message::text.eq("it was 2 eggs")).await?.unwrap();
    let spent = AiUsage::query()
        .filter(AiUsage::message_id.eq(message.id))
        .get()
        .await?;
    assert_eq!(spent.len(), 3, "the intent, the Memory check and the correction");

    latest_activity(&member).await?.undo().await?;
    let items = meal.items().await?;
    assert_eq!((items[1].amount.as_str(), items[1].calories), ("1 egg", 90));

    Ok(())
}

#[laravel::test]
async fn a_correction_only_sees_the_members_own_entries(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    let theirs = WeighIn::first_where(WeighIn::user_id.eq(someone_else.id))
        .await?
        .unwrap();
    fake_ai(
        &app,
        FakeAi::new()
            .decides("correction", 0.91)
            .decides("nothing", 0.9)
            .replies(calls(
                "change_weigh_in",
                json!({ "weigh_in_id": theirs.id, "weight_kg": 40 }),
            )),
    );

    send(&app, &member, "my weight was 40").await;

    assert_eq!(WeighIn::find_or_fail(theirs.id).await?.weight_kg, 58.5);
    assert!(
        reply_to("my weight was 40")
            .await?
            .text
            .starts_with("Which log should I change?")
    );

    Ok(())
}

#[laravel::test]
async fn yesterdays_breakfast_lands_on_yesterday(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch(1)),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "yesterday I forgot lunch: cơm tấm").await;

    let meal = Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal");
    let yesterday = today(&member).yesterday().unwrap();
    assert_eq!(meal.day, yesterday);
    assert_eq!(app::day::clock(meal.eaten_at, &member.time_zone)?, "12:30");
    assert!(ai.generations()[0].system.contains("Today is"));
    let reply = reply_to("yesterday I forgot lunch: cơm tấm").await?;
    assert_eq!(
        reply.text,
        "Logged 760 kcal for yesterday. That Day comes to 760 kcal and 34 g protein."
    );

    Ok(())
}

#[laravel::test]
async fn more_than_thirty_days_back_is_refused(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch(31)),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "lunch 31 days ago was cơm tấm").await;

    assert!(Meal::first_where(Meal::user_id.eq(member.id)).await?.is_none());
    assert_eq!(
        reply_to("lunch 31 days ago was cơm tấm").await?.text,
        app::day::TOO_FAR_BACK
    );

    Ok(())
}

#[laravel::test]
async fn backdated_weigh_ins_and_workouts_land_on_their_day(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("weigh_in", 0.93)
            .decides("nothing", 0.9)
            .decides("workout", 0.93)
            .decides("nothing", 0.9)
            .replies(calls(
                "log_workout",
                json!({
                    "exercises": [{ "name": "squat", "sets": [{ "weight_kg": 60, "reps": 8 }] }],
                    "note": null,
                    "days_ago": 2
                }),
            )),
    );
    let member = onboarded_member().await?;
    let today = today(&member);

    send(&app, &member, "yesterday I weighed 59.1").await;
    send(&app, &member, "did squats two days back, 60 for 8").await;

    let weigh_in = WeighIn::first_where(WeighIn::weight_kg.eq(59.1))
        .await?
        .expect("a Weigh-in");
    assert_eq!(
        app::day::of(weigh_in.weighed_at, &member.time_zone)?,
        today.yesterday().unwrap()
    );
    assert!(
        reply_to("yesterday I weighed 59.1")
            .await?
            .text
            .ends_with("It counts for yesterday.")
    );

    let workout = Workout::first_where(Workout::user_id.eq(member.id))
        .await?
        .expect("a Workout");
    let day = app::day::of(workout.performed_at, &member.time_zone)?;
    assert_eq!((today - day).get_days(), 2);

    Ok(())
}

#[laravel::test]
async fn the_activity_page_lists_changes_newest_first_with_their_message(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("weigh_in", 0.93)
            .decides("memory", 0.9)
            .replies(calls("remember", json!({ "facts": ["Doesn't eat beef"] }))),
    );
    let member = onboarded_member().await?;
    send(&app, &member, "62.3").await;
    send(&app, &member, "62.4, and I don't eat beef").await;
    let memory = Memory::first_where(Memory::user_id.eq(member.id))
        .await?
        .expect("a Memory");

    let page = app.get("/activity").acting_as(&member).await;
    page.assert_ok()
        .assert_inertia()
        .component("Activity")
        .has_count("activities", 3)
        .equals("activities.0.subject", "weigh_in")
        .equals("activities.0.summary", "Weigh-in 62.4 kg")
        .equals("activities.0.source.text", "62.4, and I don't eat beef")
        .equals("activities.1.subject", "memory")
        .equals("activities.1.summary", "Saved a Memory: Doesn't eat beef")
        .equals("activities.2.summary", "Weigh-in 62.3 kg")
        .equals("activities.2.source.text", "62.3")
        .equals("activities.2.undone_time", Value::Null);

    let memory_item = Activity::first_where(Activity::subject_type.eq(Subject::Memory))
        .await?
        .unwrap();
    app.post(format!("/activity/{}/undo", memory_item.id))
        .acting_as(&member)
        .from("/activity")
        .await
        .assert_redirect_to("/activity");

    assert!(Memory::find(memory.id).await?.is_none());
    app.get("/activity")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("activities.1.action", "added");
    assert!(Activity::find_or_fail(memory_item.id).await?.is_undone());

    Ok(())
}

#[laravel::test]
async fn another_members_activity_cannot_be_undone(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    let weigh_in = WeighIn::first_where(WeighIn::user_id.eq(someone_else.id))
        .await?
        .unwrap();
    let theirs = laravel::model::create!(Activity {
        user_id: someone_else.id,
        subject_type: Subject::WeighIn,
        subject_id: weigh_in.id,
        summary: "Weigh-in 58.5 kg",
    })
    .await?;

    app.post(format!("/activity/{}/undo", theirs.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    assert!(WeighIn::find(weigh_in.id).await?.is_some());
    app.get("/activity")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("activities", 0);

    Ok(())
}

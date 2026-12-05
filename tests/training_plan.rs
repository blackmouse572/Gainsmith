mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall};
use app::models::{
    AiConnection, BodyStats, Card, DayDraft, ExerciseTarget, Message, PlanDraft, PlanSource, PlannedDay, TrainingPlan,
    User, WeighIn, Workout,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use support::onboarded_member;

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// The main model calling save_training_plan with these arguments.
fn reads(arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "save_training_plan".into(),
            arguments,
        }],
        ..Generated::default()
    }
}

fn push_pull_legs() -> Value {
    json!({
        "name": "Push / Pull / Legs",
        "days": [
            { "weekday": 1, "name": "Push", "exercises": [
                { "name": "Bench press", "sets": 4, "reps": 8, "weight_kg": 60 },
                { "name": "Dips", "sets": 3, "reps": 12 }
            ] },
            { "weekday": 3, "name": "Pull", "exercises": [
                { "name": "Deadlift", "sets": 3, "reps": 5, "weight_kg": 90 }
            ] },
            { "weekday": 5, "name": "Legs", "exercises": [
                { "name": "Squat", "sets": 4, "reps": 8, "weight_kg": 70 }
            ] }
        ]
    })
}

fn upper_lower() -> Value {
    json!({
        "name": "Upper / Lower",
        "days": [
            { "weekday": 1, "name": "Upper A", "exercises": [{ "name": "Bench press", "sets": 5, "reps": 5 }] },
            { "weekday": 2, "name": "Lower A", "exercises": [{ "name": "Squat", "sets": 5, "reps": 5 }] }
        ]
    })
}

/// A Member who has connected their AI and reached the Training Plan step.
async fn member_at_the_plan_step() -> laravel::Result<User> {
    let member = User::factory().create().await?;
    create!(BodyStats::factory() { user_id: member.id }).await?;
    create!(WeighIn {
        user_id: member.id,
        weight_kg: 58.5,
        weighed_at: laravel::now().timestamp(),
    })
    .await?;
    create!(AiConnection::factory() { user_id: member.id }).await?;

    Ok(member)
}

async fn plan_for(member: &User, name: &str, days: &[(i64, &str)]) -> laravel::Result<TrainingPlan> {
    let draft = PlanDraft {
        name: name.into(),
        days: days
            .iter()
            .map(|(weekday, day_name)| DayDraft {
                weekday: *weekday,
                name: (*day_name).into(),
                exercises: vec![ExerciseTarget {
                    name: "Bench press".into(),
                    sets: 4,
                    reps: 8,
                    weight_kg: Some(60.0),
                }],
            })
            .collect(),
    };

    TrainingPlan::save_draft(member.id, &draft, PlanSource::Text, None)
        .await?
        .confirm()
        .await
}

async fn send(app: &Application, member: &User, text: &str) -> laravel::Result<Message> {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", text)])
        .await
        .assert_redirect_to("/");
    let asked = Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

#[laravel::test]
async fn connecting_the_ai_leads_to_the_training_plan_step(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member_at_the_plan_step().await?;

    app.get("/onboarding/training-plan")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("onboarding/TrainingPlan")
        .equals("progress.number", 4)
        .equals("progress.label", "Training Plan")
        .equals("progress.back", "/onboarding/ai")
        .equals("draft", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_typed_plan_becomes_planned_days_only_after_the_member_confirms(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().replies(reads(push_pull_legs())));
    let member = member_at_the_plan_step().await?;

    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .from("/onboarding/training-plan")
        .form([(
            "text",
            "T2 Push: Bench press 60kg 4x8, Dips 3x12\nT4 Pull: Deadlift 90kg 3x5\nT6 Legs: Squat 70kg 4x8",
        )])
        .await
        .assert_redirect_to("/onboarding/training-plan");

    assert!(matches!(ai.calls()[..], [FakeCall::Generate { images: 0, .. }]));
    assert!(
        TrainingPlan::current(member.id).await?.is_none(),
        "nothing is saved before Confirm"
    );

    app.get("/onboarding/training-plan")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("draft.name", "Push / Pull / Legs")
        .equals("draft.source", "text")
        .has_count("draft.days", 3)
        .equals("draft.days.0.name", "Push")
        .equals("draft.days.0.weekday", 1)
        .equals("draft.days.0.exercises.0.name", "Bench press")
        .equals("draft.days.0.exercises.0.weight_kg", 60.0)
        .equals("draft.days.0.exercises.1.weight_kg", Value::Null);

    app.post("/onboarding/training-plan/confirmation")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/daily-target");

    let plan = TrainingPlan::current(member.id).await?.expect("a saved plan");
    assert_eq!(plan.name, "Push / Pull / Legs");
    let days = plan.days().await?;
    assert_eq!(
        days.iter()
            .map(|day| (day.weekday, day.name.as_str()))
            .collect::<Vec<_>>(),
        [(1, "Push"), (3, "Pull"), (5, "Legs")]
    );

    Ok(())
}

#[laravel::test]
async fn a_photo_of_the_plan_is_sent_to_the_main_model_and_kept(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let ai = fake_ai(&app, FakeAi::new().replies(reads(push_pull_legs())));
    let member = member_at_the_plan_step().await?;

    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .from("/onboarding/training-plan")
        .attach("photo", Attachment::fake_image("plan-thang-12.png", 640, 480))
        .await
        .assert_redirect_to("/onboarding/training-plan");

    assert!(matches!(ai.calls()[..], [FakeCall::Generate { images: 1, .. }]));
    let draft = TrainingPlan::draft_of(member.id).await?.expect("a draft");
    assert_eq!(draft.source, PlanSource::Photo);
    disk.assert_exists(draft.photo_path.as_deref().expect("a stored photo"))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_message_without_a_plan_asks_again(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().replies(Generated::default()));
    let member = member_at_the_plan_step().await?;

    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .from("/onboarding/training-plan")
        .form([("text", "my PT will send it soon")])
        .await
        .assert_redirect_to("/onboarding/training-plan")
        .assert_invalid(&["text"]);
    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .from("/onboarding/training-plan")
        .form([("text", "  ")])
        .await
        .assert_invalid(&["text"]);

    assert!(TrainingPlan::draft_of(member.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_member_can_fix_a_day_before_saving(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().replies(reads(push_pull_legs())));
    let member = member_at_the_plan_step().await?;
    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .form([("text", "push pull legs")])
        .await;
    let draft = TrainingPlan::draft_of(member.id).await?.expect("a draft");
    let push = draft.days().await?.remove(0);

    app.put(format!("/planned-days/{}", push.id))
        .acting_as(&member)
        .from("/onboarding/training-plan")
        .json(json!({
            "name": "Push A",
            "exercises": [
                { "name": "Incline bench press", "sets": 4, "reps": 10, "weight_kg": 50 },
                { "name": "Dips", "sets": 3, "reps": 12, "weight_kg": null }
            ]
        }))
        .await
        .assert_redirect_to("/onboarding/training-plan");

    let push = draft.days().await?.remove(0);
    assert_eq!(push.name, "Push A");
    assert_eq!(push.exercises[0].name, "Incline bench press");
    assert_eq!((push.exercises[0].sets, push.exercises[0].reps), (4, 10));
    assert_eq!(push.exercises[1].weight_kg, None);

    let stranger = onboarded_member().await?;
    app.put(format!("/planned-days/{}", push.id))
        .acting_as(&stranger)
        .json(json!({ "name": "Mine", "exercises": [{ "name": "Curl", "sets": 3, "reps": 12 }] }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn skipping_the_plan_still_completes_onboarding(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member_at_the_plan_step().await?;

    app.get("/onboarding")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/daily-target");
    app.post("/onboarding/daily-target")
        .acting_as(&member)
        .await
        .assert_redirect_to("/");
    app.get("/").acting_as(&member).await.assert_ok();

    assert!(TrainingPlan::current(member.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn retaking_the_photo_throws_the_draft_away(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().replies(reads(push_pull_legs())));
    let member = member_at_the_plan_step().await?;
    app.post("/onboarding/training-plan")
        .acting_as(&member)
        .form([("text", "push pull legs")])
        .await;

    app.delete("/onboarding/training-plan")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/training-plan");

    assert!(TrainingPlan::draft_of(member.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn replacing_the_plan_in_the_thread_waits_for_confirm_and_keeps_the_old_one(
    app: Application,
) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("training_plan", 0.93)
            .replies(reads(upper_lower())),
    );
    let member = onboarded_member().await?;
    let old = plan_for(&member, "Push / Pull / Legs", &[(1, "Push"), (3, "Pull"), (5, "Legs")]).await?;
    let old_days = old.days().await?;

    let reply = send(
        &app,
        &member,
        "my PT wants me on upper/lower: Mon upper bench 5x5, Tue lower squat 5x5",
    )
    .await?;

    let Card::Plan(card) = &reply.cards[0] else {
        panic!("expected a Plan Card, got {:?}", reply.cards);
    };
    assert_eq!(card.name, "Upper / Lower");
    assert_eq!(card.replaces.as_deref(), Some("Push / Pull / Legs"));
    assert_eq!(card.days.len(), 2);
    assert_eq!(
        TrainingPlan::current(member.id).await?.map(|plan| plan.id),
        Some(old.id)
    );

    app.post(format!("/training-plans/{}/confirmation", card.training_plan_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    let current = TrainingPlan::current(member.id).await?.expect("the new plan");
    assert_eq!(current.id, card.training_plan_id);
    let old = TrainingPlan::find_or_fail(old.id).await?;
    assert!(old.replaced_at.is_some());
    assert_eq!(
        old.days().await?,
        old_days,
        "past Workouts keep the Planned Days they followed"
    );

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "plan")
        .equals("messages.1.cards.0.state", "saved");

    Ok(())
}

#[laravel::test]
async fn cancel_on_a_plan_card_keeps_the_current_plan(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("training_plan", 0.93)
            .replies(reads(upper_lower())),
    );
    let member = onboarded_member().await?;
    let old = plan_for(&member, "Push / Pull / Legs", &[(1, "Push")]).await?;

    let reply = send(&app, &member, "new plan: upper lower").await?;
    let Card::Plan(card) = &reply.cards[0] else {
        panic!("expected a Plan Card");
    };

    let stranger = onboarded_member().await?;
    app.post(format!("/training-plans/{}/confirmation", card.training_plan_id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.delete(format!("/training-plans/{}", card.training_plan_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(
        TrainingPlan::current(member.id).await?.map(|plan| plan.id),
        Some(old.id)
    );
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.state", "cancelled");

    Ok(())
}

#[laravel::test]
async fn whats_today_answers_with_the_planned_day(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    plan_for(&member, "Push / Pull / Legs", &[(1, "Push"), (3, "Pull"), (5, "Legs")]).await?;
    // 02:30 on Thursday in Ho Chi Minh City is still Wednesday's Day...
    app.travel_to("2026-12-02T19:30:00Z".parse::<Timestamp>()?);

    let reply = send(&app, &member, "What's today?").await?;

    assert!(ai.calls().is_empty(), "plain matching needs no model");
    assert!(reply.text.starts_with("Today is Pull: Bench press."), "{}", reply.text);
    let Card::PlannedDay(card) = &reply.cards[0] else {
        panic!("expected a Planned Day Card, got {:?}", reply.cards);
    };
    assert_eq!(card.day.to_string(), "2026-12-02");
    assert_eq!(card.planned_day.name, "Pull");

    Ok(())
}

#[laravel::test]
async fn whats_today_on_a_rest_day_names_the_next_planned_day(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    plan_for(&member, "Push / Pull / Legs", &[(1, "Push"), (3, "Pull"), (5, "Legs")]).await?;
    // Tuesday 1 December, 10:00 in Ho Chi Minh City.
    app.travel_to("2026-12-01T03:00:00Z".parse::<Timestamp>()?);

    let reply = send(&app, &member, "what's today").await?;

    assert_eq!(reply.text, "Today is a rest day. Next up is Pull on Wednesday.");
    assert!(reply.cards.is_empty());
    assert!(
        PlannedDay::for_day(member.id, "2026-12-01".parse()?).await?.is_none(),
        "Tuesday has no Planned Day"
    );

    Ok(())
}

#[laravel::test]
async fn whats_today_without_a_plan_asks_for_one(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    let reply = send(&app, &member, "What's today?").await?;

    assert!(
        reply.text.starts_with("You don't have a Training Plan yet."),
        "{}",
        reply.text
    );

    Ok(())
}

#[laravel::test]
async fn a_workout_card_shows_planned_against_done(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.93)
            .decides("nothing", 0.9)
            .replies(Generated {
                tool_calls: vec![ToolCall {
                    id: "call_1".into(),
                    name: "log_workout".into(),
                    arguments: json!({
                        "exercises": [{ "name": "Squat", "written": "squat", "sets": [
                            { "weight_kg": 60, "reps": 8 },
                            { "weight_kg": 60, "reps": 8 },
                            { "weight_kg": 60, "reps": 7 }
                        ] }],
                        "note": null,
                        "reply": "Squats done, legs shaking yet? 😄"
                    }),
                }],
                ..Generated::default()
            })
            .decides("workout", 0.93)
            .decides("nothing", 0.9)
            .replies(Generated {
                tool_calls: vec![ToolCall {
                    id: "call_2".into(),
                    name: "log_workout".into(),
                    arguments: json!({
                        "exercises": [{ "name": "Leg Press", "written": "leg press", "sets": [
                            { "weight_kg": 100, "reps": 12 },
                            { "weight_kg": 100, "reps": 12 },
                            { "weight_kg": 100, "reps": 12 }
                        ] }],
                        "note": null,
                        "reply": null
                    }),
                }],
                ..Generated::default()
            })
            .decides("new", 0.95),
    );
    let member = onboarded_member().await?;
    let legs = PlanDraft {
        name: "Legs".into(),
        days: vec![DayDraft {
            weekday: 1,
            name: "Legs".into(),
            exercises: vec![
                ExerciseTarget {
                    name: "Squat".into(),
                    sets: 4,
                    reps: 8,
                    weight_kg: Some(60.0),
                },
                ExerciseTarget {
                    name: "Leg press".into(),
                    sets: 3,
                    reps: 12,
                    weight_kg: None,
                },
            ],
        }],
    };
    TrainingPlan::save_draft(member.id, &legs, PlanSource::Text, None)
        .await?
        .confirm()
        .await?;
    // Monday 7 December, 18:00 in Ho Chi Minh City.
    app.travel_to("2026-12-07T11:00:00Z".parse::<Timestamp>()?);

    let reply = send(&app, &member, "squat 60 for 8, 8, 7").await?;

    assert!(
        reply.text == "Squats done, legs shaking yet? 😄 That's 1 of 2 planned for Legs.",
        "{}",
        reply.text
    );
    let Some(Card::Workout(card)) = reply.cards.first() else {
        panic!("expected a Workout Card, got {:?}", reply.cards);
    };
    let planned = card.planned.as_ref().expect("planned against done");
    assert_eq!((planned.done, planned.total), (1, 2));
    assert_eq!(planned.remaining[0].name, "Leg press");

    let workout = Workout::find_or_fail(card.workout_id).await?;
    let monday = PlannedDay::for_day(member.id, "2026-12-07".parse()?)
        .await?
        .expect("Legs");
    assert_eq!(workout.planned_day_id, Some(monday.id));

    // A second Workout later that Day counts the squats already done.
    app.travel_to("2026-12-07T12:00:00Z".parse::<Timestamp>()?);
    let reply = send(&app, &member, "leg press 100 for 12, 12, 12").await?;
    let Some(Card::Workout(card)) = reply.cards.first() else {
        panic!("expected a Workout Card, got {:?}", reply.cards);
    };
    let planned = card.planned.as_ref().expect("planned against done");
    assert_eq!((planned.done, planned.total), (2, 2));
    assert!(planned.remaining.is_empty());

    Ok(())
}

#[laravel::test]
async fn context_shows_the_current_training_plan(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan", Value::Null);

    plan_for(&member, "Push / Pull / Legs", &[(1, "Push"), (3, "Pull")]).await?;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan.name", "Push / Pull / Legs")
        .has_count("context.training_plan.days", 2)
        .equals("context.training_plan.days.1.name", "Pull");

    Ok(())
}

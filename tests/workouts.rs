mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall};
use app::models::{
    Activity, Card, DayDraft, Exercise, ExerciseTarget, Message, PlanDraft, PlanSource, TrainingPlan, User, Workout,
    WorkoutCard, WorkoutSet,
};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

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

async fn workout_card(text: &str) -> laravel::Result<WorkoutCard> {
    let reply = reply_to(text).await?;
    match reply.cards.first() {
        Some(Card::Workout(card)) => Ok(card.clone()),
        _ => panic!("expected a Workout Card, got {:?} ({})", reply.cards, reply.text),
    }
}

async fn exercise_names(member: &User) -> laravel::Result<Vec<String>> {
    Ok(Exercise::of(member.id)
        .await?
        .into_iter()
        .map(|exercise| exercise.name)
        .collect())
}

/// Each set as "weight×reps" with its Exercise's name, in the order logged.
async fn sets_of(member: &User) -> laravel::Result<Vec<(String, String)>> {
    let workouts = Workout::query().filter(Workout::user_id.eq(member.id)).get().await?;
    let sets = WorkoutSet::query()
        .filter(WorkoutSet::workout_id.is_in(workouts.keys()))
        .order_by(WorkoutSet::id.asc())
        .get()
        .await?;

    let mut named = Vec::new();
    for set in sets {
        let exercise = Exercise::find_or_fail(set.exercise_id).await?;
        let weight = set.weight_kg.map(|kg| kg.to_string()).unwrap_or_default();
        named.push((exercise.name, format!("{weight}×{}", set.reps)));
    }

    Ok(named)
}

fn decisions(ai: &FakeAi) -> usize {
    ai.calls()
        .into_iter()
        .filter(|call| matches!(call, FakeCall::Decide { .. }))
        .count()
}

#[laravel::test]
async fn sets_and_the_note_are_saved_and_shown_on_the_card(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("workout", 0.93));
    let member = onboarded_member().await?;

    send(&app, &member, "squat 60 for 8, 8, 7, knee felt tight").await;

    assert_eq!(
        sets_of(&member).await?,
        [
            ("Squat".to_string(), "60×8".to_string()),
            ("Squat".into(), "60×8".into()),
            ("Squat".into(), "60×7".into()),
        ]
    );
    let workout = Workout::first_where(Workout::user_id.eq(member.id)).await?.unwrap();
    assert_eq!(workout.note.as_deref(), Some("knee felt tight"));

    let reply = reply_to("squat 60 for 8, 8, 7, knee felt tight").await?;
    assert_eq!(reply.text, "Logged 3 sets of Squat. Squat is a new Exercise.");
    let card = workout_card("squat 60 for 8, 8, 7, knee felt tight").await?;
    assert_eq!(card.workout_id, workout.id);
    assert_eq!(card.note.as_deref(), Some("knee felt tight"));
    assert_eq!(card.exercises[0].name, "Squat");
    assert!(card.exercises[0].new);
    assert_eq!(card.exercises[0].sets.len(), 3);

    let activity = Activity::find_or_fail(card.activity_id).await?;
    assert_eq!(activity.subject_id, workout.id);
    assert_eq!(activity.summary, "Workout: Squat 3 sets");

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "workout")
        .equals("messages.1.cards.0.note", "knee felt tight")
        .equals("messages.1.cards.0.exercises.0.sets.2.weight_kg", 60.0)
        .equals("messages.1.cards.0.exercises.0.sets.2.reps", 7)
        .equals("messages.1.cards.0.undone", false);

    Ok(())
}

#[laravel::test]
async fn bench_bb_bench_and_day_nguc_resolve_to_one_exercise(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let bench = Exercise::create_named(member.id, "bench").await?;
    let same = format!("exercise_{}", bench.id);
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .decides(&same, 0.88)
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .decides(&same, 0.91),
    );

    send(&app, &member, "bench 80x8x3").await;
    assert_eq!(decisions(&ai), 0, "a known Exercise in set notation needs no model");

    send(&app, &member, "BB bench 82.5x5").await;
    send(&app, &member, "đẩy ngực 80x8").await;
    assert_eq!(decisions(&ai), 6, "intent, Memory and Exercise for each");

    send(&app, &member, "Đẩy Ngực 85x3, bb bench 85x2").await;
    assert_eq!(decisions(&ai), 6, "both names are aliases now");

    assert_eq!(exercise_names(&member).await?, ["Bench"]);
    assert_eq!(sets_of(&member).await?.len(), 7);
    assert_eq!(bench.aliases().await?, ["bench", "bb bench", "đẩy ngực"]);
    assert!(!workout_card("BB bench 82.5x5").await?.exercises[0].new);

    Ok(())
}

#[laravel::test]
async fn a_new_exercise_is_created_when_nothing_matches(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    Exercise::create_named(member.id, "Bench press").await?;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .decides("new", 0.95)
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .decides("exercise_1", 0.4)
            .refuses(),
    );

    send(&app, &member, "squat 100x5x5").await;
    send(&app, &member, "RDL 90x8").await;

    assert_eq!(exercise_names(&member).await?, ["Bench press", "RDL", "Squat"]);
    assert!(
        workout_card("RDL 90x8").await?.exercises[0].new,
        "unsure models make a new Exercise"
    );

    Ok(())
}

#[laravel::test]
async fn the_main_model_reads_sets_plain_matching_cannot(app: Application) -> laravel::Result<()> {
    let call = ToolCall {
        id: "call_1".into(),
        name: "log_workout".into(),
        arguments: json!({
            "exercises": [{ "name": "pull ups", "sets": [
                { "weight_kg": null, "reps": 10 },
                { "weight_kg": null, "reps": 8 },
                { "weight_kg": null, "reps": 8 }
            ] }],
            "note": "grip gave out"
        }),
    };
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("workout", 0.9).replies(Generated {
            tool_calls: vec![call],
            ..Generated::default()
        }),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "pull ups 10, 8, 8 till my grip gave out").await;

    assert!(ai.calls().contains(&FakeCall::Generate {
        model: "anthropic/claude-sonnet-4.5".into(),
        images: 0,
    }));
    assert_eq!(
        sets_of(&member).await?,
        [
            ("Pull ups".to_string(), "×10".to_string()),
            ("Pull ups".into(), "×8".into()),
            ("Pull ups".into(), "×8".into()),
        ]
    );
    let card = workout_card("pull ups 10, 8, 8 till my grip gave out").await?;
    assert_eq!(card.note.as_deref(), Some("grip gave out"));
    assert_eq!(card.exercises[0].sets[0].weight_kg, None);

    Ok(())
}

#[laravel::test]
async fn unreadable_sets_get_an_example_instead_of_a_guess(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("workout", 0.9));
    let member = onboarded_member().await?;

    send(&app, &member, "did legs today").await;

    assert!(reply_to("did legs today").await?.text.contains("bench 80x8x3"));
    assert_eq!(Workout::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn undo_removes_the_workout_and_its_sets(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("workout", 0.9));
    let member = onboarded_member().await?;
    send(&app, &member, "bench 80x8x3").await;
    let card = workout_card("bench 80x8x3").await?;

    app.post(format!("/activity/{}/undo", card.activity_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(Workout::query().count().await?, 0);
    assert_eq!(WorkoutSet::query().count().await?, 0);
    assert!(Activity::find_or_fail(card.activity_id).await?.is_undone());
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.undone", true);

    Ok(())
}

#[laravel::test]
async fn merging_two_exercises_moves_every_set_to_the_survivor(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let bench = Exercise::create_named(member.id, "Bench press").await?;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .decides("new", 0.9),
    );
    send(&app, &member, "bench press 80x8x2").await;
    send(&app, &member, "BB bench 80x6x3").await;
    let bb_bench = Exercise::find_by_name(member.id, "bb bench").await?.unwrap();
    assert_eq!(exercise_names(&member).await?, ["BB bench", "Bench press"]);

    app.post(format!("/exercises/{}/merge", bb_bench.id))
        .acting_as(&member)
        .from("/exercises")
        .form([("into", bench.id.to_string())])
        .await
        .assert_redirect_to("/exercises");

    assert_eq!(exercise_names(&member).await?, ["Bench press"]);
    let sets = sets_of(&member).await?;
    assert_eq!(sets.len(), 5);
    assert!(sets.iter().all(|(name, _)| name == "Bench press"));
    assert_eq!(
        Exercise::find_by_name(member.id, "BB Bench")
            .await?
            .map(|exercise| exercise.id),
        Some(bench.id),
        "the merged name still resolves"
    );

    app.get("/exercises")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Exercises")
        .has_count("exercises", 1)
        .equals("exercises.0.name", "Bench press")
        .equals("exercises.0.sets", 5)
        .equals("exercises.0.aliases", json!(["bench press", "bb bench"]));

    Ok(())
}

#[laravel::test]
async fn renaming_keeps_old_names_and_refuses_a_clash(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let bench = Exercise::create_named(member.id, "bench").await?;
    Exercise::create_named(member.id, "Squat").await?;

    app.put(format!("/exercises/{}", bench.id))
        .acting_as(&member)
        .from("/exercises")
        .form([("name", "  Bench   press ")])
        .await
        .assert_redirect_to("/exercises");
    assert_eq!(Exercise::find_or_fail(bench.id).await?.name, "Bench press");
    assert_eq!(bench.aliases().await?, ["bench", "bench press"]);

    app.put(format!("/exercises/{}", bench.id))
        .acting_as(&member)
        .from("/exercises")
        .form([("name", "squat")])
        .await
        .assert_redirect_back_with_errors(&["name"]);
    assert_eq!(Exercise::find_or_fail(bench.id).await?.name, "Bench press");

    Ok(())
}

#[laravel::test]
async fn another_members_exercises_are_not_found(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let owner = onboarded_member().await?;
    let stranger = onboarded_member().await?;
    let bench = Exercise::create_named(owner.id, "Bench").await?;
    let theirs = Exercise::create_named(stranger.id, "Squat").await?;
    let mine = Exercise::create_named(stranger.id, "Row").await?;

    app.put(format!("/exercises/{}", bench.id))
        .acting_as(&stranger)
        .form([("name", "Mine now")])
        .await
        .assert_not_found();
    app.post(format!("/exercises/{}/merge", bench.id))
        .acting_as(&stranger)
        .form([("into", theirs.id.to_string())])
        .await
        .assert_not_found();
    app.post(format!("/exercises/{}/merge", mine.id))
        .acting_as(&stranger)
        .from("/exercises")
        .form([("into", bench.id.to_string())])
        .await
        .assert_redirect_back_with_errors(&["into"]);

    assert_eq!(exercise_names(&owner).await?, ["Bench"]);
    assert_eq!(exercise_names(&stranger).await?, ["Row", "Squat"]);
    app.get("/exercises")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .has_count("exercises", 2);

    Ok(())
}

fn target(name: &str, sets: i64, reps: i64, weight_kg: f64) -> ExerciseTarget {
    ExerciseTarget {
        name: name.into(),
        sets,
        reps,
        weight_kg: Some(weight_kg),
    }
}

#[laravel::test]
async fn the_workout_card_shows_planned_against_done(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let bench = Exercise::create_named(member.id, "Bench press").await?;
    Exercise::create_named(member.id, "Squat").await?;
    let draft = PlanDraft {
        name: "Full body".into(),
        days: vec![DayDraft {
            weekday: 3,
            name: "Wednesday A".into(),
            exercises: vec![target("Bench press", 3, 8, 80.0), target("Squat", 3, 5, 100.0)],
        }],
    };
    TrainingPlan::save_draft(member.id, &draft, PlanSource::Text, None)
        .await?
        .confirm()
        .await?;
    // Wednesday evening in Ho Chi Minh City.
    app.travel_to("2026-12-02T11:00:00Z".parse::<Timestamp>()?);

    send(&app, &member, "bench press 80x8x3").await;

    let card = workout_card("bench press 80x8x3").await?;
    assert_eq!(card.exercises[0].exercise_id, bench.id);
    assert_eq!(card.exercises[0].target, Some(target("Bench press", 3, 8, 80.0)));
    let planned = card.planned.expect("planned against done");
    assert_eq!((planned.name.as_str(), planned.total), ("Wednesday A", 2));
    assert_eq!(planned.left, [target("Squat", 3, 5, 100.0)]);
    assert!(
        reply_to("bench press 80x8x3")
            .await?
            .text
            .ends_with("Still planned for Wednesday A: Squat."),
        "{}",
        reply_to("bench press 80x8x3").await?.text
    );

    send(&app, &member, "squat 100x5x3").await;

    let card = workout_card("squat 100x5x3").await?;
    assert!(card.planned.expect("planned against done").left.is_empty());
    assert!(
        reply_to("squat 100x5x3")
            .await?
            .text
            .ends_with("That's everything planned for Wednesday A.")
    );
    assert_eq!(
        Workout::query()
            .get()
            .await?
            .iter()
            .map(|workout| workout.planned_day_id.is_some())
            .collect::<Vec<_>>(),
        [true, true]
    );
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.planned.left.0.name", "Squat")
        .equals("messages.1.cards.0.exercises.0.target.sets", 3);

    Ok(())
}

#[laravel::test]
async fn without_a_plan_the_workout_card_has_no_planned_part(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    Exercise::create_named(member.id, "Bench press").await?;

    send(&app, &member, "bench press 80x8x3").await;

    let card = workout_card("bench press 80x8x3").await?;
    assert!(card.planned.is_none());
    assert!(card.exercises[0].target.is_none());

    Ok(())
}

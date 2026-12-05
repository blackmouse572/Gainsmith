mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall};
use app::models::{Action, Activity, Card, Exercise, Language, Message, User, Workout, WorkoutCard, WorkoutSet};
use laravel::model::update;
use laravel::testing::prelude::*;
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
        let reps = set.reps.map(|reps| reps.to_string()).unwrap_or_else(|| "?".into());
        named.push((exercise.name, format!("{weight}×{reps}")));
    }

    Ok(named)
}

/// The main model's log_workout call: each exercise as (standard name, the Member's words, [(kg, reps)]).
type Sets<'a> = &'a [(Option<f64>, i64)];

fn reads(exercises: &[(&str, &str, Sets)], note: Option<&str>, reply: Option<&str>) -> Generated {
    let exercises: Vec<_> = exercises
        .iter()
        .map(|(name, written, sets)| {
            json!({
                "name": name,
                "written": written,
                "sets": sets.iter().map(|(kg, reps)| json!({ "weight_kg": kg, "reps": reps })).collect::<Vec<_>>(),
            })
        })
        .collect();

    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "log_workout".into(),
            arguments: json!({ "exercises": exercises, "note": note, "reply": reply }),
        }],
        ..Generated::default()
    }
}

/// A Member who has set Vietnamese as their language.
async fn vietnamese_member() -> laravel::Result<User> {
    let mut member = onboarded_member().await?;
    update!(member { language: Language::Vi }).await?;

    Ok(member)
}

fn decisions(ai: &FakeAi) -> usize {
    ai.calls()
        .into_iter()
        .filter(|call| matches!(call, FakeCall::Decide { .. }))
        .count()
}

#[laravel::test]
async fn sets_and_the_note_are_saved_and_shown_on_the_card(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new().decides("workout", 0.93).replies(reads(
            &[("Squat", "squat", &[(Some(60.0), 8), (Some(60.0), 8), (Some(60.0), 7)])],
            Some("knee felt tight"),
            None,
        )),
    );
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
    assert_eq!(
        reply.text,
        "Nice work! Logged 3 sets of Squat. Squat is a new Exercise."
    );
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
            .replies(reads(&[("Bench", "BB bench", &[(Some(82.5), 5)])], None, None))
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .replies(reads(&[("Bench Press", "đẩy ngực", &[(Some(80.0), 8)])], None, None))
            .decides(&same, 0.91),
    );

    send(&app, &member, "bench 80x8x3").await;
    assert_eq!(decisions(&ai), 0, "a known Exercise in set notation needs no model");

    send(&app, &member, "BB bench 82.5x5").await;
    assert_eq!(
        decisions(&ai),
        2,
        "the main model used the Member's own name, so it matched plainly"
    );
    send(&app, &member, "đẩy ngực 80x8").await;
    assert_eq!(decisions(&ai), 5, "intent, Memory and Exercise");

    send(&app, &member, "Đẩy Ngực 85x3, bb bench 85x2").await;
    assert_eq!(decisions(&ai), 5, "both names are aliases now");

    assert_eq!(exercise_names(&member).await?, ["Bench"]);
    assert_eq!(sets_of(&member).await?.len(), 7);
    assert_eq!(bench.aliases().await?, ["bench", "bb bench", "bench press", "đẩy ngực"]);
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
            .replies(reads(&[("Squat", "squat", &[(Some(100.0), 5); 5])], None, None))
            .decides("new", 0.95)
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .replies(reads(&[("Romanian Deadlift", "RDL", &[(Some(90.0), 8)])], None, None))
            .decides("exercise_1", 0.4)
            .refuses(),
    );

    send(&app, &member, "squat 100x5x5").await;
    send(&app, &member, "RDL 90x8").await;

    assert_eq!(
        exercise_names(&member).await?,
        ["Bench press", "Romanian Deadlift", "Squat"]
    );
    assert!(
        Exercise::find_by_name(member.id, "rdl").await?.is_some(),
        "the Member's words are an alias"
    );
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
    let member = onboarded_member().await?;
    Exercise::create_named(member.id, "bench").await?;
    fake_ai(&app, FakeAi::new());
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
            .replies(reads(&[("BB bench", "BB bench", &[(Some(80.0), 6); 3])], None, None))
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

const JADENS_LIST: &str = "À hôm nay tập\n1. Đẩy ngực\n2. máy mà cái chân xoạc sang 2 bên";

#[laravel::test]
async fn exercises_named_without_sets_are_logged_and_asked_about(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("workout", 0.9).decides("nothing", 0.9).replies(reads(
            &[
                ("Bench Press", "Đẩy ngực", &[]),
                ("Hip Abduction Machine", "máy mà cái chân xoạc sang 2 bên", &[]),
            ],
            None,
            Some("Ghi rồi nha: Bench Press với Hip Abduction 💪 Mỗi bài mấy kg, mấy rep, mấy hiệp? Gõ kiểu \"đẩy ngực 50x8x3\" là được."),
        )).decides("new", 0.95),
    );
    let member = onboarded_member().await?;

    send(&app, &member, JADENS_LIST).await;

    assert_eq!(exercise_names(&member).await?, ["Bench Press", "Hip Abduction Machine"]);
    assert_eq!(
        sets_of(&member).await?,
        [
            ("Bench Press".to_string(), "×?".to_string()),
            ("Hip Abduction Machine".into(), "×?".into()),
        ]
    );
    let reply = reply_to(JADENS_LIST).await?;
    assert!(reply.text.starts_with("Ghi rồi nha"), "{}", reply.text);
    let card = workout_card(JADENS_LIST).await?;
    assert!(
        card.exercises
            .iter()
            .all(|exercise| exercise.sets.is_empty() && exercise.new)
    );
    let bench = Exercise::find_by_name(member.id, "đẩy ngực")
        .await?
        .expect("the Member's words match");
    assert_eq!(bench.name, "Bench Press");

    let system = ai.generations().pop().expect("the main model read the list").system;
    assert!(system.contains("standard gym name"), "{system}");
    assert!(system.contains("never invent any"), "{system}");

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.exercises.0.name", "Bench Press")
        .equals("messages.1.cards.0.exercises.0.sets", json!([]));

    Ok(())
}

#[laravel::test]
async fn the_sets_sent_next_fill_in_the_same_workout(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .replies(reads(
                &[
                    ("Bench Press", "Đẩy ngực", &[]),
                    ("Hip Abduction Machine", "máy mà cái chân xoạc sang 2 bên", &[]),
                ],
                None,
                Some("Ghi rồi nha!"),
            ))
            .decides("new", 0.95),
    );
    let member = vietnamese_member().await?;
    send(&app, &member, JADENS_LIST).await;

    send(&app, &member, "đẩy ngực 50x8x3").await;

    assert_eq!(Workout::query().count().await?, 1, "no second Workout");
    assert_eq!(
        sets_of(&member).await?,
        [
            ("Hip Abduction Machine".to_string(), "×?".to_string()),
            ("Bench Press".into(), "50×8".into()),
            ("Bench Press".into(), "50×8".into()),
            ("Bench Press".into(), "50×8".into()),
        ]
    );
    let reply = reply_to("đẩy ngực 50x8x3").await?;
    assert_eq!(
        reply.text,
        "Ngon lành! Đã ghi 3 hiệp Bench Press. Hip Abduction Machine mấy kg, mấy rep, mấy hiệp? Gõ kiểu \
         \"Hip Abduction Machine 60x10x3\" là được."
    );
    let card = workout_card("đẩy ngực 50x8x3").await?;
    assert_eq!(card.workout_id, workout_card(JADENS_LIST).await?.workout_id);
    let change = Activity::find_or_fail(card.activity_id).await?;
    assert_eq!(change.action, Action::Changed);

    app.post(format!("/activity/{}/undo", change.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");
    assert_eq!(
        sets_of(&member).await?.len(),
        2,
        "Undo puts the Workout back to waiting for sets"
    );

    Ok(())
}

#[laravel::test]
async fn nothing_readable_gets_a_friendly_nudge_in_the_members_language(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .replies(Generated::default())
            .decides("workout", 0.9)
            .decides("nothing", 0.9)
            .replies(Generated {
                text: "Hôm nay tập ngực hay lưng thế bro?".into(),
                ..Generated::default()
            }),
    );
    let member = vietnamese_member().await?;

    send(&app, &member, "nay tập mệt quá").await;
    send(&app, &member, "tập xong rồi").await;

    assert!(reply_to("nay tập mệt quá").await?.text.contains("đẩy ngực 60x10x3"));
    assert_eq!(
        reply_to("tập xong rồi").await?.text,
        "Hôm nay tập ngực hay lưng thế bro?"
    );
    assert_eq!(Workout::query().count().await?, 0);

    Ok(())
}

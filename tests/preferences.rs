mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated};
use app::models::{
    Card, CheckIn, CheckInKind, DayDraft, ExerciseTarget, Memory, MemorySource, Message, PlanDraft, PlanSource,
    TrainingPlan, Units, User, WeekStart, WeighIn,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use support::onboarded_member;

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

fn preferences(changes: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut form = vec![
        ("units", "metric"),
        ("language", "en"),
        ("appearance", "system"),
        ("week_starts", "monday"),
        ("reads_photos", "true"),
        ("asks_when_unsure", "true"),
        ("suggests_meals", "true"),
        ("remembers", "true"),
        ("edits_plan_from_chat", "true"),
        ("uses_instructions", "true"),
    ];
    for (key, value) in changes {
        form.retain(|(field, _)| field != key);
        form.push((key, value));
    }
    form
}

async fn save(app: &Application, member: &User, changes: &[(&'static str, &'static str)]) -> laravel::Result<User> {
    app.put("/settings/preferences")
        .acting_as(member)
        .from("/settings/preferences")
        .form(preferences(changes))
        .await
        .assert_redirect_to("/settings/preferences");

    User::find_or_fail(member.id).await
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
async fn preferences_show_the_settings_and_the_newest_memories(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    for text in [
        "Doesn't eat beef",
        "Trains at 6 pm",
        "Prefers soy milk",
        "Lactose intolerant",
    ] {
        create!(Memory {
            user_id: member.id,
            text,
            source: MemorySource::Context,
        })
        .await?;
    }

    app.get("/settings/preferences")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Preferences")
        .equals("preferences.units", "metric")
        .equals("preferences.appearance", "system")
        .equals("preferences.remembers", true)
        .has_count("memories", 3)
        .equals("memories.0.text", "Lactose intolerant")
        .equals("more_memories", 1);

    Ok(())
}

#[laravel::test]
async fn saving_preferences_keeps_every_choice(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    let member = save(
        &app,
        &member,
        &[
            ("units", "stone"),
            ("language", "vi"),
            ("appearance", "dark"),
            ("remembers", "false"),
            ("about_me", "  Office job, no beef.  "),
            ("coach_style", "Short and direct."),
        ],
    )
    .await?;

    assert_eq!(member.units, Units::Stone);
    assert_eq!(member.language, app::models::Language::Vi);
    assert_eq!(member.appearance, app::models::Appearance::Dark);
    assert!(!member.remembers);
    assert!(member.reads_photos);
    assert_eq!(member.about_me, "Office job, no beef.");
    assert_eq!(member.coach_style, "Short and direct.");

    Ok(())
}

#[laravel::test]
async fn instructions_longer_than_the_limit_are_refused(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let long: &'static str = Box::leak("a".repeat(1501).into_boxed_str());

    app.put("/settings/preferences")
        .acting_as(&member)
        .from("/settings/preferences")
        .form(preferences(&[("about_me", long)]))
        .await
        .assert_redirect_back_with_errors(&["about_me"]);

    Ok(())
}

#[laravel::test]
async fn the_week_start_moves_the_weekly_review(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    CheckIn::add_built_ins(&member).await?;
    let review = || async {
        CheckIn::query()
            .filter(CheckIn::user_id.eq(member.id))
            .filter(CheckIn::kind.eq(CheckInKind::WeeklyReview))
            .first()
            .await
            .map(Option::unwrap)
    };
    assert_eq!(review().await?.weekday, Some(7));

    let member = save(&app, &member, &[("week_starts", "saturday")]).await?;

    assert_eq!(member.week_starts, WeekStart::Saturday);
    let moved = review().await?;
    assert_eq!(moved.weekday, Some(5), "the week ends on Friday");
    assert_eq!(
        moved
            .due_at
            .in_tz(&member.time_zone)?
            .date()
            .weekday()
            .to_monday_one_offset(),
        5
    );

    Ok(())
}

#[laravel::test]
async fn the_coach_replies_in_the_members_language_and_follows_their_instructions(
    app: Application,
) -> laravel::Result<()> {
    let reply = Generated {
        text: "Chào buổi sáng!".into(),
        ..Generated::default()
    };
    let ai = fake_ai(&app, FakeAi::new().decides("small_talk", 0.95).replies(reply));
    let member = onboarded_member().await?;
    let member = save(
        &app,
        &member,
        &[
            ("language", "vi"),
            ("units", "imperial"),
            ("coach_style", "Numbers first, no pep talk."),
        ],
    )
    .await?;

    send(&app, &member, "good morning coach").await?;

    let system = ai.generations().last().expect("a generation").system.clone();
    assert!(system.contains("Reply in Vietnamese"), "{system}");
    assert!(system.contains("pounds (lb)"), "{system}");
    assert!(system.contains("Numbers first, no pep talk."), "{system}");

    Ok(())
}

#[laravel::test]
async fn instructions_turned_off_are_kept_but_not_used(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("small_talk", 0.95).replies(Generated::default()),
    );
    let member = onboarded_member().await?;
    let member = save(
        &app,
        &member,
        &[
            ("coach_style", "Numbers first, no pep talk."),
            ("uses_instructions", "false"),
        ],
    )
    .await?;

    send(&app, &member, "good morning coach").await?;

    let system = ai.generations().last().expect("a generation").system.clone();
    assert!(!system.contains("Numbers first"), "{system}");
    assert_eq!(member.coach_style, "Numbers first, no pep talk.");

    Ok(())
}

#[laravel::test]
async fn a_bare_number_is_read_in_the_members_units(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let member = save(&app, &member, &[("units", "imperial")]).await?;

    let reply = send(&app, &member, "137.4").await?;

    let latest = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::id.desc())
        .first()
        .await?
        .expect("a Weigh-in");
    assert_eq!(latest.weight_kg, 62.32);
    assert!(reply.text.starts_with("Logged 137.4 lb."), "{}", reply.text);
    assert!(ai.calls().is_empty(), "plain matching needs no model");

    Ok(())
}

#[laravel::test]
async fn without_asking_the_agent_acts_on_its_likeliest_reading(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("weigh_in", 0.5).refuses());
    let member = onboarded_member().await?;
    let member = save(&app, &member, &[("asks_when_unsure", "false"), ("remembers", "false")]).await?;

    let reply = send(&app, &member, "61.8 after the gym").await?;

    assert!(
        matches!(reply.cards.first(), Some(Card::WeighIn(_))),
        "a Weigh-in, not a Question Card"
    );
    assert!(reply.text.starts_with("Logged 61.8 kg."), "{}", reply.text);

    Ok(())
}

#[laravel::test]
async fn nothing_is_remembered_when_remembering_is_off(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("small_talk", 0.95).replies(Generated::default()),
    );
    let member = onboarded_member().await?;
    let member = save(&app, &member, &[("remembers", "false")]).await?;

    send(&app, &member, "I don't eat beef, by the way").await?;

    assert_eq!(ai.calls().len(), 2, "one decision and the reply, no Memory check");
    assert!(Memory::of(member.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_plan_stays_put_when_chat_may_not_change_it(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("training_plan", 0.95));
    let member = onboarded_member().await?;
    let draft = PlanDraft {
        name: "PPL".into(),
        days: vec![DayDraft {
            weekday: 1,
            name: "Push".into(),
            exercises: vec![ExerciseTarget {
                name: "Bench press".into(),
                sets: 4,
                reps: 8,
                weight_kg: Some(60.0),
            }],
        }],
    };
    let plan = TrainingPlan::save_draft(member.id, &draft, PlanSource::Text, None)
        .await?
        .confirm()
        .await?;
    let mut member = member;
    update!(member {
        edits_plan_from_chat: false
    })
    .await?;

    let reply = send(&app, &member, "swap bench for incline dumbbell press").await?;

    assert!(
        reply.text.contains("Update the Training Plan from chat"),
        "{}",
        reply.text
    );
    assert_eq!(
        TrainingPlan::current(member.id).await?.map(|current| current.id),
        Some(plan.id)
    );

    Ok(())
}

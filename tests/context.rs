mod support;

use app::models::{
    BodyStats, DailyTarget, DayDraft, ExerciseTarget, Memory, MemorySource, PlanDraft, PlanSource, TargetSource,
    TrainingPlan, User, WeighIn,
};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

async fn member_on_the_food_step() -> laravel::Result<User> {
    let member = User::factory().create().await?;
    create!(BodyStats::factory() { user_id: member.id }).await?;
    create!(WeighIn {
        user_id: member.id,
        weight_kg: 58.5,
        weighed_at: laravel::now().timestamp(),
    })
    .await?;

    Ok(member)
}

async fn texts(member: &User) -> laravel::Result<Vec<String>> {
    let mut texts: Vec<String> = Memory::of(member.id)
        .await?
        .into_iter()
        .map(|memory| memory.text)
        .collect();
    texts.sort();
    Ok(texts)
}

#[laravel::test]
async fn food_preferences_come_after_body_stats(app: Application) -> laravel::Result<()> {
    let member = member_on_the_food_step().await?;

    app.get("/onboarding/food")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("onboarding/FoodPreferences")
        .equals("progress.number", 2)
        .equals("progress.label", "Food")
        .equals("progress.back", "/onboarding/body")
        .has_count("suggested_loves", 9)
        .has_count("answers.loves", 0);

    Ok(())
}

#[laravel::test]
async fn food_preferences_from_onboarding_appear_as_memories(app: Application) -> laravel::Result<()> {
    let member = member_on_the_food_step().await?;

    app.put("/onboarding/food")
        .acting_as(&member)
        .form([
            ("loves[]", "Cơm tấm sườn"),
            ("loves[]", "Phở bò"),
            ("avoids[]", "Lòng (offal)"),
            ("note", "  About 120k VND a day, I eat lunch near work "),
        ])
        .await
        .assert_redirect_to("/onboarding/ai");

    assert_eq!(
        texts(&member).await?,
        [
            "About 120k VND a day, I eat lunch near work",
            "Avoids Lòng (offal)",
            "Loves Cơm tấm sườn",
            "Loves Phở bò",
        ]
    );
    assert!(
        Memory::of(member.id)
            .await?
            .iter()
            .all(|memory| memory.source == MemorySource::Onboarding)
    );

    // Coming back shows the answers, and answering again replaces them rather than adding more.
    app.get("/onboarding/food")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("answers.loves", json!(["Cơm tấm sườn", "Phở bò"]))
        .equals("answers.avoids", json!(["Lòng (offal)"]))
        .equals("answers.note", "About 120k VND a day, I eat lunch near work");
    app.put("/onboarding/food")
        .acting_as(&member)
        .form([("loves[]", "Bánh mì chảo")])
        .await;
    assert_eq!(texts(&member).await?, ["Loves Bánh mì chảo"]);
    app.get("/onboarding/food")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("suggested_loves", 10);

    Ok(())
}

#[laravel::test]
async fn food_preferences_can_be_skipped(app: Application) -> laravel::Result<()> {
    let member = member_on_the_food_step().await?;

    app.put("/onboarding/food")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/ai");
    assert!(Memory::of(member.id).await?.is_empty());

    app.put("/onboarding/food")
        .acting_as(&member)
        .from("/onboarding/food")
        .form([("note", "x".repeat(141))])
        .await
        .assert_redirect_back_with_errors(&["note"]);

    Ok(())
}

#[laravel::test]
async fn context_shows_the_members_own_memories_body_and_daily_target(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    create!(Memory::factory() { user_id: member.id, text: "Doesn't eat beef" }).await?;
    create!(Memory::factory() { user_id: member.id, text: "Trains at 6 AM on weekdays" }).await?;
    create!(Memory::factory() { user_id: someone_else.id, text: "Allergic to peanuts" }).await?;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Context")
        .has_count("context.memories", 2)
        .equals("context.memories.0.text", "Trains at 6 AM on weekdays")
        .equals("context.memories.1.text", "Doesn't eat beef")
        .equals("context.daily_target.calories", 2800)
        .equals("context.daily_target.protein_g", 110)
        .equals("context.body.weight_kg", 58.5)
        .equals("context.body.height_cm", 172.0)
        .equals("context.body.goal_weight_kg", 65.0);

    // The Thread's WorkPanel shows the same Context.
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Thread")
        .has_count("context.memories", 2);

    Ok(())
}

#[laravel::test]
async fn the_body_weight_is_the_last_seven_days_average(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    for (days_ago, weight_kg) in [(20, 55.0), (2, 59.0), (1, 59.6)] {
        create!(WeighIn {
            user_id: member.id,
            weight_kg,
            weighed_at: laravel::now().minus(days_ago.days()).timestamp(),
        })
        .await?;
    }

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.body.weight_kg", 59.0)
        .equals("context.body.weigh_ins_this_week", 3)
        .equals("context.body.started_kg", 55.0);

    Ok(())
}

#[laravel::test]
async fn the_daily_target_shows_the_pts_numbers_first(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 3100,
        protein_g: 130,
        source: TargetSource::Pt,
    })
    .await?;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.daily_target.calories", 3100)
        .equals("context.daily_target.source", "pt");

    Ok(())
}

#[laravel::test]
async fn members_add_edit_and_delete_their_memories(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.post("/memories")
        .acting_as(&member)
        .from("/context")
        .form([("text", " PT says no deadlifts this month ")])
        .await
        .assert_redirect_to("/context");
    let memory = Memory::first_where(Memory::user_id.eq(member.id))
        .await?
        .expect("the Memory was added");
    assert_eq!(
        (memory.text.as_str(), memory.source),
        ("PT says no deadlifts this month", MemorySource::Context)
    );

    app.put(format!("/memories/{}", memory.id))
        .acting_as(&member)
        .from("/context")
        .form([("text", "PT says no deadlifts until January")])
        .await
        .assert_redirect_to("/context");
    assert_eq!(texts(&member).await?, ["PT says no deadlifts until January"]);

    app.put(format!("/memories/{}", memory.id))
        .acting_as(&member)
        .from("/context")
        .form([("text", "")])
        .await
        .assert_redirect_back_with_errors(&["text"]);
    app.post("/memories")
        .acting_as(&member)
        .from("/context")
        .form([("text", "x".repeat(141))])
        .await
        .assert_redirect_back_with_errors(&["text"]);

    app.delete(format!("/memories/{}", memory.id))
        .acting_as(&member)
        .from("/context")
        .await
        .assert_redirect_to("/context");
    assert!(Memory::of(member.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn members_cannot_touch_someone_elses_memories(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    let theirs = create!(Memory::factory() { user_id: someone_else.id, text: "Allergic to peanuts" }).await?;

    app.put(format!("/memories/{}", theirs.id))
        .acting_as(&member)
        .form([("text", "Loves peanuts")])
        .await
        .assert_not_found();
    app.delete(format!("/memories/{}", theirs.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    assert_eq!(texts(&someone_else).await?, ["Allergic to peanuts"]);

    Ok(())
}

#[laravel::test]
async fn context_shows_the_confirmed_training_plan(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan", serde_json::Value::Null);

    let draft = PlanDraft {
        name: "Upper / Lower".into(),
        days: vec![DayDraft {
            weekday: 1,
            name: "Upper A".into(),
            exercises: vec![ExerciseTarget {
                name: "Bench press".into(),
                sets: 3,
                reps: 8,
                weight_kg: Some(80.0),
            }],
        }],
    };
    let plan = TrainingPlan::save_draft(member.id, &draft, PlanSource::Text, None).await?;
    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan", serde_json::Value::Null);

    plan.confirm().await?;
    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan.name", "Upper / Lower")
        .equals("context.training_plan.days.0.exercises.0.name", "Bench press");
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.training_plan.days.0.name", "Upper A");

    Ok(())
}

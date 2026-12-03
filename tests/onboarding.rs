mod support;

use app::models::{AiConnection, BodyStats, DailyTarget, Estimate, Sex, TargetSource, User, WeighIn};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

#[test]
fn the_daily_target_follows_the_formula_for_sample_members() {
    // 10 × 58.5 + 6.25 × 172 − 5 × 24 + 5 = 1,545 resting; × 1.55 for 4 days = 2,395 → 2,400.
    let minh = Estimate::calculate(Sex::Male, 24, 172.0, 4, 58.5);
    assert_eq!(
        (minh.maintenance_kcal, minh.calories, minh.protein_g),
        (2400, 2800, 110)
    );
    assert_eq!(minh.surplus_kcal, 400);

    // 480 + 1,000 − 110 − 161 = 1,209 resting; × 1.55 = 1,874 → 1,850.
    let lan = Estimate::calculate(Sex::Female, 22, 160.0, 3, 48.0);
    assert_eq!((lan.maintenance_kcal, lan.calories, lan.protein_g), (1850, 2250, 90));

    // 700 + 1,125 − 150 − 78 = 1,597 resting; × 1.2 with no training = 1,916 → 1,900.
    let an = Estimate::calculate(Sex::Unspecified, 30, 180.0, 0, 70.0);
    assert_eq!((an.maintenance_kcal, an.calories, an.protein_g), (1900, 2300, 135));

    assert!((minh.weekly_gain_kg(minh.calories) - 0.364).abs() < 0.001);
}

fn body_form(current: &str, goal: &str) -> Vec<(&'static str, String)> {
    vec![
        ("sex", "male".into()),
        ("age", "24".into()),
        ("height_cm", "172".into()),
        ("current_weight_kg", current.into()),
        ("goal_weight_kg", goal.into()),
        ("training_days", "4".into()),
        ("time_zone", "Asia/Ho_Chi_Minh".into()),
    ]
}

#[laravel::test]
async fn new_members_start_on_their_body_stats(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/onboarding")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/body");
    app.get("/onboarding/body")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("onboarding/BodyStats")
        .equals("progress.number", 1)
        .equals("time_zone", "Asia/Ho_Chi_Minh");

    Ok(())
}

#[laravel::test]
async fn invalid_body_stats_show_field_errors(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.put("/onboarding/body")
        .acting_as(&member)
        .from("/onboarding/body")
        .form(body_form("5.85", "65"))
        .await
        .assert_redirect_back_with_errors(&["current_weight_kg"]);

    app.put("/onboarding/body")
        .acting_as(&member)
        .from("/onboarding/body")
        .form(body_form("58.5", "55"))
        .await
        .assert_redirect_back_with_errors(&["goal_weight_kg"]);

    app.put("/onboarding/body")
        .acting_as(&member)
        .from("/onboarding/body")
        .form([("sex", "robot"), ("age", "9"), ("time_zone", "Mars/Base")])
        .await
        .assert_redirect_back_with_errors(&["sex", "age", "height_cm", "training_days", "time_zone"]);

    assert!(BodyStats::of(member.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn body_stats_record_the_first_weigh_in(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.put("/onboarding/body")
        .acting_as(&member)
        .form(body_form("58.5", "65"))
        .await
        .assert_redirect_to("/onboarding/food");

    let stats = BodyStats::of(member.id).await?.expect("body stats were saved");
    assert_eq!((stats.sex, stats.age, stats.goal_weight_kg), (Sex::Male, 24, 65.0));
    let weigh_in = WeighIn::latest_of(member.id)
        .await?
        .expect("the first Weigh-in was recorded");
    assert_eq!(weigh_in.weight_kg, 58.5);

    // Going back to fix the starting weight corrects that Weigh-in rather than adding another.
    app.put("/onboarding/body")
        .acting_as(&member)
        .form(body_form("59", "65"))
        .await;
    assert_eq!(
        WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await?,
        1
    );
    assert_eq!(WeighIn::latest_of(member.id).await?.map(|w| w.weight_kg), Some(59.0));

    Ok(())
}

/// A Member who has done every step except the Daily Target.
async fn member_with_body_stats() -> laravel::Result<User> {
    let member = User::factory().create().await?;
    create!(BodyStats::factory() { user_id: member.id }).await?;
    create!(AiConnection::factory() { user_id: member.id }).await?;
    create!(WeighIn {
        user_id: member.id,
        weight_kg: 58.5,
        weighed_at: laravel::now().timestamp(),
    })
    .await?;

    Ok(member)
}

#[laravel::test]
async fn the_daily_target_page_explains_the_numbers(app: Application) -> laravel::Result<()> {
    let member = member_with_body_stats().await?;

    app.get("/onboarding/daily-target")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("onboarding/DailyTarget")
        .equals("plan.estimate.calories", 2800)
        .equals("plan.estimate.maintenance_kcal", 2400)
        .equals("plan.estimate.surplus_kcal", 400)
        .equals("plan.estimate.protein_g", 110)
        .equals("plan.estimate.protein_g_per_kg", 1.9)
        .equals("plan.goal_weight_kg", 65.0)
        .equals("progress.number", 5);

    Ok(())
}

#[laravel::test]
async fn the_daily_target_waits_for_body_stats(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/onboarding/daily-target")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/body");

    Ok(())
}

#[laravel::test]
async fn accepting_the_calculated_target_unlocks_the_thread(app: Application) -> laravel::Result<()> {
    let member = member_with_body_stats().await?;

    app.post("/onboarding/daily-target")
        .acting_as(&member)
        .await
        .assert_redirect_to("/");

    let target = DailyTarget::current(member.id).await?.expect("the target was saved");
    assert_eq!(
        (target.calories, target.protein_g, target.source),
        (2800, 110, TargetSource::Calculated)
    );
    app.get("/").acting_as(&member).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn adjusted_numbers_are_saved_as_adjusted(app: Application) -> laravel::Result<()> {
    let member = member_with_body_stats().await?;

    app.post("/onboarding/daily-target/adjust")
        .acting_as(&member)
        .form([("calories", "3000"), ("protein_g", "120")])
        .await
        .assert_redirect_to("/");

    let target = DailyTarget::current(member.id).await?.expect("the target was saved");
    assert_eq!(
        (target.calories, target.protein_g, target.source),
        (3000, 120, TargetSource::Adjusted)
    );

    app.post("/onboarding/daily-target/adjust")
        .acting_as(&member)
        .from("/onboarding/daily-target/adjust")
        .form([("calories", "300"), ("protein_g", "")])
        .await
        .assert_redirect_back_with_errors(&["calories", "protein_g"]);

    Ok(())
}

#[laravel::test]
async fn pt_numbers_take_precedence(app: Application) -> laravel::Result<()> {
    let member = member_with_body_stats().await?;

    app.post("/onboarding/daily-target/pt")
        .acting_as(&member)
        .form([("calories", "3100"), ("protein_g", "130")])
        .await
        .assert_redirect_to("/");
    app.post("/onboarding/daily-target/adjust")
        .acting_as(&member)
        .form([("calories", "2600"), ("protein_g", "100")])
        .await;

    let target = DailyTarget::current(member.id).await?.expect("a target exists");
    assert_eq!(
        (target.calories, target.protein_g, target.source),
        (3100, 130, TargetSource::Pt)
    );

    Ok(())
}

#[laravel::test]
async fn the_thread_stays_locked_until_onboarding_is_done(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    app.get("/")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/body");

    let member = member_with_body_stats().await?;
    app.get("/")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/daily-target");
    app.get("/context")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/daily-target");

    let member = onboarded_member().await?;
    app.get("/").acting_as(&member).await.assert_ok();
    app.get("/onboarding").acting_as(&member).await.assert_redirect_to("/");

    Ok(())
}

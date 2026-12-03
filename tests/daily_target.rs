mod support;

use app::models::{Action, Activity, DailyTarget, Subject, TargetSource, User};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

async fn current(member: &User) -> laravel::Result<(i64, i64, TargetSource)> {
    let target = DailyTarget::current(member.id).await?.expect("a Daily Target");
    Ok((target.calories, target.protein_g, target.source))
}

async fn edit(app: &Application, member: &User, from: &str, form: &[(&str, &str)]) {
    app.put("/daily-target")
        .acting_as(member)
        .from(from)
        .form(form.to_vec())
        .await
        .assert_redirect_to(from);
}

#[laravel::test]
async fn members_edit_their_daily_target_in_settings(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    edit(
        &app,
        &member,
        "/settings/targets",
        &[("calories", "3000"), ("protein_g", "130")],
    )
    .await;

    assert_eq!(current(&member).await?, (3000, 130, TargetSource::Adjusted));
    let activity = Activity::first_where(Activity::user_id.eq(member.id))
        .await?
        .expect("the change is in Activity");
    assert_eq!(activity.subject_type, Subject::DailyTarget);
    assert_eq!(activity.action, Action::Changed);
    assert_eq!(activity.summary, "Daily Target 2,800 → 3,000 kcal, 110 → 130 g protein");

    app.get("/settings/targets")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("target.calories", 3000)
        .equals("target.protein_g", 130)
        .equals("target.source", "adjusted")
        .equals("target.undo_activity_id", activity.id);

    Ok(())
}

#[laravel::test]
async fn undo_brings_the_old_target_back(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    edit(&app, &member, "/context", &[("calories", "3200"), ("protein_g", "110")]).await;
    let activity = Activity::first_where(Activity::user_id.eq(member.id))
        .await?
        .expect("the change is in Activity");
    assert_eq!(activity.summary, "Daily Target 2,800 → 3,200 kcal");

    app.post(format!("/activity/{}/undo", activity.id))
        .acting_as(&member)
        .from("/context")
        .await
        .assert_redirect_to("/context");

    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Calculated));
    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.daily_target.calories", 2800)
        .equals("context.daily_target.undo_activity_id", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn saving_the_same_numbers_records_nothing(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    edit(
        &app,
        &member,
        "/settings/targets",
        &[("calories", "2800"), ("protein_g", "110")],
    )
    .await;

    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Calculated));
    assert!(Activity::first_where(Activity::user_id.eq(member.id)).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn an_edit_of_the_pts_numbers_stays_the_pts(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 3100,
        protein_g: 130,
        source: TargetSource::Pt,
    })
    .await?;

    edit(&app, &member, "/context", &[("calories", "3300"), ("protein_g", "140")]).await;

    assert_eq!(current(&member).await?, (3300, 140, TargetSource::Pt));
    let activity = Activity::first_where(Activity::user_id.eq(member.id))
        .await?
        .expect("the change is in Activity");
    assert_eq!(
        activity.summary,
        "Daily Target 3,100 → 3,300 kcal, 130 → 140 g protein, your PT's numbers"
    );

    Ok(())
}

#[laravel::test]
async fn members_mark_new_numbers_as_their_pts(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    edit(
        &app,
        &member,
        "/settings/targets",
        &[("calories", "2800"), ("protein_g", "110"), ("from_pt", "true")],
    )
    .await;

    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Pt));
    let activity = Activity::first_where(Activity::user_id.eq(member.id))
        .await?
        .expect("the change is in Activity");
    assert_eq!(activity.summary, "Daily Target marked as your PT's numbers");

    Ok(())
}

#[laravel::test]
async fn the_numbers_must_be_believable(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.put("/daily-target")
        .acting_as(&member)
        .from("/settings/targets")
        .form([("calories", "500"), ("protein_g", "")])
        .await
        .assert_redirect_back_with_errors(&["calories", "protein_g"]);
    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Calculated));

    Ok(())
}

#[laravel::test]
async fn the_members_own_edit_is_not_credited_to_the_weekly_review(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    edit(&app, &member, "/context", &[("calories", "3000"), ("protein_g", "110")]).await;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("context.daily_target.source", "adjusted")
        .equals("context.daily_target.from_weekly_review", false);

    Ok(())
}

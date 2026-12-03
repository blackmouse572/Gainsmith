mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, ToolCall};
use app::models::{Action, Activity, DailyTarget, Message, Subject, TargetSource, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use support::onboarded_member;

async fn current(member: &User) -> laravel::Result<(i64, i64, TargetSource)> {
    let target = DailyTarget::current(member.id).await?.expect("a Daily Target");
    Ok((target.calories, target.protein_g, target.source))
}

async fn latest_activity(member: &User) -> laravel::Result<Activity> {
    Ok(Activity::query()
        .filter(Activity::user_id.eq(member.id))
        .order_by(Activity::id.desc())
        .first()
        .await?
        .expect("an Activity item"))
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
async fn members_edit_their_pts_numbers_or_switch_back_to_their_own(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 3100,
        protein_g: 130,
        source: TargetSource::Pt,
    })
    .await?;

    edit(
        &app,
        &member,
        "/context",
        &[("calories", "3300"), ("protein_g", "140"), ("from_pt", "true")],
    )
    .await;
    assert_eq!(current(&member).await?, (3300, 140, TargetSource::Pt));
    assert_eq!(
        latest_activity(&member).await?.summary,
        "Daily Target 3,100 → 3,300 kcal, 130 → 140 g protein"
    );

    edit(
        &app,
        &member,
        "/settings/targets",
        &[("calories", "3000"), ("protein_g", "140"), ("from_pt", "false")],
    )
    .await;
    assert_eq!(current(&member).await?, (3000, 140, TargetSource::Adjusted));
    let switched = latest_activity(&member).await?;
    assert_eq!(switched.summary, "Daily Target 3,300 → 3,000 kcal, your own numbers");

    app.post(format!("/activity/{}/undo", switched.id))
        .acting_as(&member)
        .from("/settings/targets")
        .await
        .assert_redirect_to("/settings/targets");
    assert_eq!(current(&member).await?, (3300, 140, TargetSource::Pt));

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

fn fake_ai(app: &Application, ai: FakeAi) {
    app.swap_as(Arc::new(ai) as Arc<dyn AiClient>);
}

fn sets_target(arguments: serde_json::Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "set_daily_target".into(),
            arguments,
        }],
        ..Generated::default()
    }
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
async fn the_coach_changes_the_daily_target_when_asked_in_the_thread(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("daily_target", 0.95)
            .decides("nothing", 0.9)
            .replies(sets_target(json!({ "calories": 3000, "protein_g": 160 })))
            .decides("asked", 0.95),
    );

    let reply = send(&app, &member, "set my target to 3000 kcal and 160g protein").await?;

    assert_eq!(current(&member).await?, (3000, 160, TargetSource::Adjusted));
    assert_eq!(
        reply.text,
        "Done: Daily Target 2,800 → 3,000 kcal, 110 → 160 g protein. It counts from today, and you can undo it from \
         Activity."
    );
    let activity = latest_activity(&member).await?;
    let asked = Message::first_where(Message::text.eq("set my target to 3000 kcal and 160g protein"))
        .await?
        .expect("member message");
    assert_eq!(activity.message_id, Some(asked.id));

    app.post(format!("/activity/{}/undo", activity.id))
        .acting_as(&member)
        .from("/activity")
        .await
        .assert_redirect_to("/activity");
    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Calculated));

    Ok(())
}

#[laravel::test]
async fn the_coach_keeps_the_pts_numbers_unless_told_otherwise(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("daily_target", 0.95)
            .decides("nothing", 0.9)
            .replies(sets_target(json!({ "calories": 3100, "numbers_from": "pt" })))
            .decides("asked", 0.95),
    );

    send(&app, &member, "my PT says 3100 kcal now").await?;

    assert_eq!(current(&member).await?, (3100, 110, TargetSource::Pt));

    Ok(())
}

#[laravel::test]
async fn the_gate_holds_back_a_target_change_nobody_asked_for(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    fake_ai(
        &app,
        FakeAi::new()
            .decides("daily_target", 0.95)
            .decides("nothing", 0.9)
            .replies(sets_target(json!({ "calories": 4000 })))
            .decides("not_asked", 0.95),
    );

    let reply = send(&app, &member, "is my target too low?").await?;

    assert_eq!(current(&member).await?, (2800, 110, TargetSource::Calculated));
    assert!(
        reply.text.starts_with("I didn't change the Daily Target"),
        "{}",
        reply.text
    );
    assert!(Activity::first_where(Activity::user_id.eq(member.id)).await?.is_none());

    Ok(())
}

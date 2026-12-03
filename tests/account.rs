mod support;

use app::models::{AiConnection, BodyStats, DailyTarget, User, WeighIn};
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;

use support::onboarded_member;

async fn owned_rows(member: &User) -> laravel::Result<usize> {
    let body_stats = BodyStats::query()
        .filter(BodyStats::user_id.eq(member.id))
        .count()
        .await?;
    let weigh_ins = WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await?;
    let daily_targets = DailyTarget::query()
        .filter(DailyTarget::user_id.eq(member.id))
        .count()
        .await?;
    let ai = AiConnection::of(member.id).await?.map_or(0, |_| 1);
    let mut thread = 0;
    for table in ["messages", "activities", "ai_usage"] {
        thread += db::table(table).filter(col("user_id").eq(member.id)).count().await?;
    }

    Ok((body_stats + weigh_ins + daily_targets + thread) as usize + ai)
}

/// A Thread message, the Activity item it logged and the AI usage it cost.
async fn post_in_the_thread(member: &User) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::table("messages")
        .insert(values! {
            user_id: member.id,
            author: "member",
            text: "58.9 this morning",
            status: "done",
            created_at: now,
            updated_at: now,
        })
        .await?;
    let message_id: i64 = db::table("messages")
        .filter(col("user_id").eq(member.id))
        .max("id")
        .await?
        .expect("a message");
    db::table("activities")
        .insert(values! {
            user_id: member.id,
            message_id: message_id,
            subject_type: "weigh_in",
            subject_id: 1,
            summary: "Weigh-in 58.9 kg",
            created_at: now,
            updated_at: now,
        })
        .await?;
    db::table("ai_usage")
        .insert(values! {
            user_id: member.id,
            message_id: message_id,
            provider: "open_router",
            model: "anthropic/claude-sonnet-4.5",
            purpose: "message",
            input_tokens: 900,
            output_tokens: 40,
            created_at: now,
            updated_at: now,
        })
        .await?;

    Ok(())
}

#[laravel::test]
async fn members_see_the_account_and_data_section(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.get("/settings/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Account")
        .equals("member.email", member.email.as_str());

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_removes_the_member_and_everything_they_own(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    post_in_the_thread(&member).await?;
    post_in_the_thread(&someone_else).await?;
    assert_eq!(owned_rows(&member).await?, 7);
    // A session on another device.
    db::table("sessions")
        .insert(values! {
            id: "phone-session",
            user_id: member.id,
            payload: "",
            last_activity: laravel::now().timestamp(),
        })
        .await?;

    app.delete("/settings/account")
        .acting_as(&member)
        .from("/settings/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_missing("users", json!({ "id": member.id })).await;
    app.assert_database_missing("sessions", json!({ "user_id": member.id }))
        .await;
    assert_eq!(owned_rows(&member).await?, 0);

    app.assert_database_has("users", json!({ "id": someone_else.id })).await;
    assert_eq!(owned_rows(&someone_else).await?, 7);

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_needs_the_members_password(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    for password in ["", "not-my-password"] {
        app.delete("/settings/account")
            .acting_as(&member)
            .from("/settings/account")
            .form([("password", password)])
            .await
            .assert_redirect_back_with_errors(&["password"]);
    }

    app.assert_database_has("users", json!({ "id": member.id })).await;
    assert_eq!(owned_rows(&member).await?, 4);

    Ok(())
}

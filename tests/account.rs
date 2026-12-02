mod support;

use app::models::{AiConnection, BodyStats, DailyTarget, User, WeighIn};
use laravel::db::{self, values};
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

    Ok((body_stats + weigh_ins + daily_targets) as usize + ai)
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
    assert_eq!(owned_rows(&member).await?, 4);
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
    assert_eq!(owned_rows(&someone_else).await?, 4);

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

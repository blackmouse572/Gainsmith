mod support;

use app::models::User;
use laravel::testing::prelude::*;

use support::onboarded_member;

fn form(converses: Option<&'static str>) -> Vec<(&'static str, &'static str)> {
    let mut form = vec![
        ("units", "metric"),
        ("language", "en"),
        ("appearance", "system"),
        ("week_starts", "monday"),
    ];
    form.extend(converses.map(|on| ("converses", on)));
    form
}

async fn save(app: &Application, member: &User, converses: Option<&'static str>) -> laravel::Result<User> {
    app.put("/settings/preferences")
        .acting_as(member)
        .from("/settings/preferences")
        .form(form(converses))
        .await
        .assert_redirect_to("/settings/preferences");

    User::find_or_fail(member.id).await
}

#[laravel::test]
async fn a_new_member_does_not_talk_with_the_coach(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    assert!(!member.converses);
    app.get("/settings/preferences")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("preferences.converses", false);

    Ok(())
}

#[laravel::test]
async fn turning_it_on_is_saved_and_shown(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    let member = save(&app, &member, Some("true")).await?;
    assert!(member.converses);
    app.get("/settings/preferences")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("preferences.converses", true);

    Ok(())
}

#[laravel::test]
async fn leaving_the_field_out_turns_it_off(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    assert!(save(&app, &member, Some("true")).await?.converses);

    assert!(!save(&app, &member, None).await?.converses);

    Ok(())
}

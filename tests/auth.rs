use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_register_and_login_pages(app: Application) {
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Register");
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");
}

#[laravel::test]
async fn members_are_kept_out_of_register_and_login(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/register").acting_as(&member).await.assert_redirect_to("/");
    app.get("/login").acting_as(&member).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn registering_logs_the_member_in_and_starts_onboarding(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Minh Tran"),
            ("email", "Minh.Tran@Example.com"),
            ("password", "lift-heavy-eat-more"),
        ])
        .await
        .assert_redirect_to("/onboarding")
        .assert_authenticated();

    let member = User::first_where(User::email.eq("minh.tran@example.com"))
        .await?
        .expect("the Member was created");
    assert_eq!(member.name, "Minh Tran");

    Ok(())
}

#[laravel::test]
async fn registering_needs_a_name_a_valid_email_and_a_long_enough_password(app: Application) {
    app.post("/register")
        .from("/register")
        .form([("name", ""), ("email", "minh"), ("password", "short")])
        .await
        .assert_redirect_back_with_errors(&["name", "email", "password"])
        .assert_guest();
}

#[laravel::test]
async fn an_email_can_only_be_registered_once(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "minh@example.com" }).await?;

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Minh"),
            ("email", "MINH@example.com"),
            ("password", "lift-heavy-eat-more"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn members_can_log_in(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { password: "password" }).await?;

    let response = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;

    response
        .assert_redirect_to("/")
        .assert_authenticated_as(&member)
        .assert_cookie_missing("remember_web");

    app.get("/progress")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/onboarding/body");

    Ok(())
}

#[laravel::test]
async fn remember_me_keeps_the_member_logged_in(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .form([
            ("email", member.email.as_str()),
            ("password", "password"),
            ("remember", "on"),
        ])
        .await
        .assert_authenticated_as(&member)
        .assert_cookie_present("remember_web");

    Ok(())
}

#[laravel::test]
async fn logging_in_returns_members_to_the_page_they_asked_for(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { password: "password" }).await?;

    let guest = app.get("/progress").await;
    guest.assert_redirect_to("/login");

    app.post("/login")
        .with_cookies_from(&guest)
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/progress");

    Ok(())
}

#[laravel::test]
async fn wrong_credentials_show_an_error_on_the_email_field(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .from("/login")
        .form([("email", member.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failed_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { password: "password" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", member.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_redirect_back_with_errors(&["email"]);
    }

    app.post("/login")
        .from("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn logging_out_ends_the_session_and_returns_to_login(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&member)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

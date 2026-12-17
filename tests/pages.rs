mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi};
use laravel::testing::prelude::*;

use support::onboarded_member;

#[laravel::test]
async fn the_thread_is_the_home_page(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.get("/")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Thread")
        .has("member");

    Ok(())
}

#[laravel::test]
async fn pages_outside_production_turn_on_agentation(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("agentation", true);
}

#[laravel::test]
async fn every_app_shell_destination_renders_its_page(app: Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(FakeAi::new()) as Arc<dyn AiClient>);
    let member = onboarded_member().await?;

    for (path, component) in [
        ("/progress", "Progress"),
        ("/context", "Context"),
        ("/activity", "Activity"),
        ("/settings/ai", "settings/AiProviders"),
    ] {
        app.get(path)
            .acting_as(&member)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    for path in [
        "/",
        "/onboarding",
        "/onboarding/body",
        "/onboarding/ai",
        "/progress",
        "/context",
        "/activity",
        "/settings",
        "/settings/ai",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
}

#[laravel::test]
async fn unknown_pages_are_not_found(app: Application) {
    app.get("/memory").await.assert_not_found();
}

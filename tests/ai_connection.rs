mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, JEV, Provider};
use app::models::{AiConnection, BodyStats, User, WeighIn};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

const KEY: &str = "sk-or-v1-3c9e1b04d2c8a47f7f3a";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn member_on_the_ai_step() -> laravel::Result<User> {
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

fn key_form(provider: &str, key: &str) -> Vec<(&'static str, String)> {
    vec![("provider", provider.into()), ("api_key", key.into())]
}

#[laravel::test]
async fn members_connect_their_ai_after_their_body_stats(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member_on_the_ai_step().await?;

    app.get("/onboarding")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/ai");
    app.get("/")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/ai");
    app.get("/onboarding/ai")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("onboarding/ConnectAi")
        .equals("progress.number", 3)
        .equals("progress.label", "Connect your AI")
        .equals("ai.connection", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_working_key_is_saved_with_jev_and_a_photo_model_picked(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new());
    let member = member_on_the_ai_step().await?;

    app.put("/ai/key")
        .acting_as(&member)
        .from("/onboarding/ai")
        .form(key_form("open_router", &format!("  {KEY} ")))
        .await
        .assert_redirect_to("/onboarding/ai");

    let connection = AiConnection::of(member.id).await?.expect("the key was saved");
    assert_eq!(connection.provider, Provider::OpenRouter);
    assert_eq!(connection.api_key.as_str(), KEY);
    assert_eq!(connection.key_last4, "7f3a");
    assert_eq!(connection.decision_model.as_deref(), Some(JEV));
    assert_eq!(connection.main_model.as_deref(), Some("anthropic/claude-sonnet-4.5"));
    assert!(connection.checked_at.is_some());
    assert_eq!(ai.calls()[0], FakeCall::Check { key: KEY.into() });

    // The key is ready, so Onboarding moves on to the Daily Target.
    app.get("/onboarding")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/daily-target");

    Ok(())
}

#[laravel::test]
async fn deep_seek_members_start_on_its_photo_model(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = member_on_the_ai_step().await?;

    app.put("/ai/key")
        .acting_as(&member)
        .form(key_form("deep_seek", "sk-5b2d0e8f9a1c3f9a"))
        .await;

    let connection = AiConnection::of(member.id).await?.expect("the key was saved");
    assert_eq!(connection.provider, Provider::DeepSeek);
    assert_eq!(connection.main_model.as_deref(), Some("deepseek-flash"));
    assert_eq!(connection.decision_model.as_deref(), Some("deepseek-flash"));

    Ok(())
}

#[laravel::test]
async fn a_rejected_key_shows_the_providers_error_and_saves_nothing(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().rejecting(KEY));
    let member = member_on_the_ai_step().await?;

    app.put("/ai/key")
        .acting_as(&member)
        .from("/onboarding/ai")
        .form(key_form("open_router", KEY))
        .await
        .assert_redirect_back_with_errors(&["api_key"])
        .assert_session_missing_input("api_key");

    assert!(AiConnection::of(member.id).await?.is_none());

    app.put("/ai/key")
        .acting_as(&member)
        .from("/onboarding/ai")
        .form(key_form("", ""))
        .await
        .assert_redirect_back_with_errors(&["provider", "api_key"]);

    Ok(())
}

#[laravel::test]
async fn the_key_is_never_sent_back_in_full(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let key = AiConnection::of(member.id)
        .await?
        .expect("connected")
        .api_key
        .as_str()
        .to_owned();

    for page in ["/onboarding/ai", "/settings/ai"] {
        app.get(page)
            .acting_as(&member)
            .await
            .assert_ok()
            .assert_dont_see(&key)
            .assert_inertia()
            .equals("ai.connection.key_last4", "7f3a")
            .missing("ai.connection.api_key");
    }

    Ok(())
}

#[laravel::test]
async fn the_main_model_must_read_photos_and_use_tools(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form([("decision_model", JEV), ("main_model", "deepseek/deepseek-v3.2")])
        .await
        .assert_redirect_back_with_errors(&["main_model"]);
    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form([("decision_model", "made-up/model"), ("main_model", JEV)])
        .await
        .assert_redirect_back_with_errors(&["decision_model", "main_model"]);

    let connection = AiConnection::of(member.id).await?.expect("connected");
    assert_eq!(connection.main_model.as_deref(), Some("anthropic/claude-sonnet-4.5"));

    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form([
            ("decision_model", "deepseek/deepseek-v3.2"),
            ("main_model", "google/gemini-2.5-flash"),
        ])
        .await
        .assert_redirect_to("/settings/ai");

    let connection = AiConnection::of(member.id).await?.expect("connected");
    assert_eq!(connection.decision_model.as_deref(), Some("deepseek/deepseek-v3.2"));
    assert_eq!(connection.main_model.as_deref(), Some("google/gemini-2.5-flash"));

    Ok(())
}

#[laravel::test]
async fn test_connection_reports_success_or_the_providers_error(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().rejecting("sk-or-v1-revoked-0000"));
    let member = onboarded_member().await?;

    app.post("/ai/check")
        .acting_as(&member)
        .from("/settings/ai")
        .await
        .assert_redirect_to("/settings/ai")
        .assert_session_missing("errors");
    assert!(ai.calls().contains(&FakeCall::Check {
        key: "sk-or-v1-test-key-7f3a".into()
    }));

    let revoked = onboarded_member().await?;
    let mut connection = AiConnection::of(revoked.id).await?.expect("connected");
    laravel::model::update!(connection {
        api_key: "sk-or-v1-revoked-0000"
    })
    .await?;

    app.post("/ai/check")
        .acting_as(&revoked)
        .from("/settings/ai")
        .await
        .assert_redirect_back_with_errors(&["api_key"]);

    Ok(())
}

#[laravel::test]
async fn settings_replace_the_key_and_keep_the_models(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.expect("connected");
    laravel::model::update!(connection {
        main_model: Some("google/gemini-2.5-flash")
    })
    .await?;

    app.get("/settings")
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/ai");
    app.get("/settings/ai")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/AiProviders")
        .equals("ai.connection.provider", "open_router")
        .equals("ai.models.0.id", JEV);

    app.put("/ai/key")
        .acting_as(&member)
        .from("/settings/ai")
        .form(key_form("open_router", "sk-or-v1-new-key-b81c"))
        .await
        .assert_redirect_to("/settings/ai");

    let connection = AiConnection::of(member.id).await?.expect("connected");
    assert_eq!(connection.api_key.as_str(), "sk-or-v1-new-key-b81c");
    assert_eq!(connection.key_last4, "b81c");
    assert_eq!(connection.main_model.as_deref(), Some("google/gemini-2.5-flash"));

    Ok(())
}

#[laravel::test]
async fn deleting_the_key_locks_the_app_until_a_new_one_is_saved(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    app.delete("/ai/key")
        .acting_as(&member)
        .from("/settings/ai")
        .await
        .assert_redirect_to("/onboarding/ai");

    assert!(AiConnection::of(member.id).await?.is_none());
    app.get("/")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/ai");
    app.get("/settings/ai")
        .acting_as(&member)
        .await
        .assert_redirect_to("/onboarding/ai");

    Ok(())
}

#[laravel::test]
async fn a_failed_key_test_keeps_the_previous_provider_and_models(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .rejecting("sk-deepseek-bad-0000")
            .rejecting("sk-or-v1-bad-0000"),
    );
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.expect("connected");
    laravel::model::update!(connection {
        decision_model: Some("deepseek/deepseek-v3.2"),
        main_model: Some("google/gemini-2.5-flash"),
    })
    .await?;

    // A switch to the other provider, and a replacement key for the same one.
    for (provider, key) in [
        ("deep_seek", "sk-deepseek-bad-0000"),
        ("open_router", "sk-or-v1-bad-0000"),
    ] {
        app.put("/ai/key")
            .acting_as(&member)
            .from("/settings/ai")
            .form(key_form(provider, key))
            .await
            .assert_redirect_back_with_errors(&["api_key"]);

        let connection = AiConnection::of(member.id).await?.expect("still connected");
        assert_eq!(connection.provider, Provider::OpenRouter);
        assert_eq!(connection.api_key.as_str(), "sk-or-v1-test-key-7f3a");
        assert_eq!(connection.decision_model.as_deref(), Some("deepseek/deepseek-v3.2"));
        assert_eq!(connection.main_model.as_deref(), Some("google/gemini-2.5-flash"));
    }

    Ok(())
}

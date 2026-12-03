mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, JEV, Provider};
use app::models::{AiConnection, Card, Message, User, WeighIn};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use support::onboarded_member;

const DEEP_SEEK_KEY: &str = "sk-deepseek-test-key-3f9a";
const JEV_KEY: &str = "sk-or-v1-jev-only-key-8b21";
const MAIN_MODEL: &str = "deepseek-flash";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// A Member who connected only DeepSeek, so the main model makes the decisions too.
async fn deep_seek_member() -> laravel::Result<User> {
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.unwrap();
    update!(connection {
        provider: Provider::DeepSeek,
        api_key: DEEP_SEEK_KEY,
        key_last4: "3f9a",
        decision_model: Some(MAIN_MODEL),
        main_model: Some(MAIN_MODEL)
    })
    .await?;

    Ok(member)
}

async fn send(app: &Application, member: &User, text: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(vec![("text", text.to_owned())])
        .await
        .assert_redirect_to("/");
}

async fn add_jev_key(app: &Application, member: &User, key: &str) -> TestResponse {
    app.put("/ai/jev-key")
        .acting_as(member)
        .from("/settings/ai")
        .form(vec![("jev_key", key.to_owned())])
        .await
}

async fn reply_to(text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

async fn weigh_ins_of(member: &User) -> laravel::Result<Vec<f64>> {
    Ok(WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|weigh_in| weigh_in.weight_kg)
        .collect())
}

/// Which key and model each intent decision ran on, in order.
fn decisions(ai: &FakeAi) -> Vec<(String, String)> {
    ai.calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Decide { key, model, question } if question == "What is the Member's message about?" => {
                Some((key, model))
            }
            _ => None,
        })
        .collect()
}

fn on(key: &str, model: &str) -> (String, String) {
    (key.to_owned(), model.to_owned())
}

#[laravel::test]
async fn with_only_deep_seek_the_main_model_decides_and_the_message_is_logged(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("weigh_in", 0.9));
    let member = deep_seek_member().await?;

    send(&app, &member, "61.8 after the gym").await;

    assert_eq!(decisions(&ai), [on(DEEP_SEEK_KEY, MAIN_MODEL)]);
    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);
    assert!(matches!(
        reply_to("61.8 after the gym").await?.cards[0],
        Card::WeighIn(_)
    ));

    Ok(())
}

#[laravel::test]
async fn low_self_reported_confidence_asks_one_short_question(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.45));
    let member = deep_seek_member().await?;

    send(&app, &member, "61.8 after the gym").await;

    assert_eq!(decisions(&ai).len(), 1, "no second model to cascade to");
    assert_eq!(weigh_ins_of(&member).await?, [58.5]);
    let reply = reply_to("61.8 after the gym").await?;
    assert_eq!(reply.cards.len(), 1);
    let Card::Question(question) = &reply.cards[0] else {
        panic!("expected a Question Card, got {:?}", reply.cards);
    };
    assert_eq!(question.question, "What should I log this as?");

    Ok(())
}

#[laravel::test]
async fn an_open_router_key_hands_decisions_to_jev_and_keeps_the_main_model(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("weigh_in", 0.9));
    let member = deep_seek_member().await?;

    add_jev_key(&app, &member, JEV_KEY)
        .await
        .assert_redirect_to("/settings/ai");

    assert_eq!(ai.calls()[0], FakeCall::Check { key: JEV_KEY.into() });
    let connection = AiConnection::of(member.id).await?.unwrap();
    assert_eq!(connection.provider, Provider::DeepSeek);
    assert_eq!(connection.decision_model.as_deref(), Some(JEV));
    assert_eq!(connection.main_model.as_deref(), Some(MAIN_MODEL));
    assert_eq!(connection.jev_key_last4.as_deref(), Some("8b21"));

    send(&app, &member, "61.8 after the gym").await;

    assert_eq!(decisions(&ai), [on(JEV_KEY, JEV)]);
    assert!(
        ai.calls()
            .iter()
            .all(|call| !matches!(call, FakeCall::Decide { key, model, .. } if model == JEV && key != JEV_KEY)),
        "every Jev decision, the Memory one too, runs on the OpenRouter key"
    );
    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);

    Ok(())
}

#[laravel::test]
async fn when_jev_is_unsure_the_deep_seek_main_model_decides(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.4).decides("weigh_in", 0.9));
    let member = deep_seek_member().await?;
    add_jev_key(&app, &member, JEV_KEY).await;

    send(&app, &member, "61.8 after the gym").await;

    assert_eq!(decisions(&ai), [on(JEV_KEY, JEV), on(DEEP_SEEK_KEY, MAIN_MODEL)]);
    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);

    Ok(())
}

#[laravel::test]
async fn a_rejected_open_router_key_changes_nothing(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().rejecting(JEV_KEY));
    let member = deep_seek_member().await?;

    add_jev_key(&app, &member, JEV_KEY)
        .await
        .assert_redirect_back_with_errors(&["jev_key"])
        .assert_session_missing_input("jev_key");

    let connection = AiConnection::of(member.id).await?.unwrap();
    assert!(connection.jev_key.is_none());
    assert_eq!(connection.decision_model.as_deref(), Some(MAIN_MODEL));

    Ok(())
}

#[laravel::test]
async fn removing_the_open_router_key_falls_back_to_the_deep_seek_only_path(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("weigh_in", 0.9));
    let member = deep_seek_member().await?;
    add_jev_key(&app, &member, JEV_KEY).await;

    app.delete("/ai/jev-key")
        .acting_as(&member)
        .from("/settings/ai")
        .await
        .assert_redirect_to("/settings/ai");

    let connection = AiConnection::of(member.id).await?.unwrap();
    assert!(connection.jev_key.is_none());
    assert_eq!(connection.jev_key_last4, None);
    assert_eq!(connection.decision_model.as_deref(), Some(MAIN_MODEL));
    assert_eq!(connection.main_model.as_deref(), Some(MAIN_MODEL));

    send(&app, &member, "61.8 after the gym").await;

    assert_eq!(decisions(&ai), [on(DEEP_SEEK_KEY, MAIN_MODEL)]);

    Ok(())
}

#[laravel::test]
async fn deep_seek_models_can_still_be_chosen(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = deep_seek_member().await?;

    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form(vec![
            ("decision_model", "deepseek-chat".to_owned()),
            ("main_model", MAIN_MODEL.to_owned()),
        ])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(
        AiConnection::of(member.id).await?.unwrap().decision_model.as_deref(),
        Some("deepseek-chat")
    );

    add_jev_key(&app, &member, JEV_KEY).await;
    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form(vec![
            ("decision_model", JEV.to_owned()),
            ("main_model", MAIN_MODEL.to_owned()),
        ])
        .await
        .assert_redirect_back_without_errors();
    app.put("/ai/models")
        .acting_as(&member)
        .from("/settings/ai")
        .form(vec![
            ("decision_model", "deepseek-chat".to_owned()),
            ("main_model", MAIN_MODEL.to_owned()),
        ])
        .await
        .assert_redirect_back_with_errors(&["decision_model"]);

    Ok(())
}

#[laravel::test]
async fn settings_show_the_open_router_keys_last_four_only(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = deep_seek_member().await?;
    add_jev_key(&app, &member, JEV_KEY).await;

    let response = app.get("/settings/ai").acting_as(&member).await;

    response
        .assert_ok()
        .assert_dont_see(JEV_KEY)
        .assert_inertia()
        .component("settings/AiProviders")
        .equals("ai.connection.jev_key_last4", "8b21")
        .equals("ai.connection.decision_model", JEV);

    Ok(())
}

#[laravel::test]
async fn switching_to_open_router_drops_the_extra_key(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = deep_seek_member().await?;
    add_jev_key(&app, &member, JEV_KEY).await;

    app.put("/ai/key")
        .acting_as(&member)
        .from("/settings/ai")
        .form(vec![
            ("provider", "open_router".to_owned()),
            ("api_key", "sk-or-v1-main-key-0c4d".to_owned()),
        ])
        .await
        .assert_redirect_to("/settings/ai");

    let connection = AiConnection::of(member.id).await?.unwrap();
    assert_eq!(connection.provider, Provider::OpenRouter);
    assert!(connection.jev_key.is_none());
    assert_eq!(connection.jev_key_last4, None);

    Ok(())
}

#[laravel::test]
async fn open_router_members_cant_add_an_extra_key(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    add_jev_key(&app, &member, JEV_KEY)
        .await
        .assert_redirect_back_with_errors(&["jev_key"]);

    assert!(ai.calls().is_empty());
    assert!(AiConnection::of(member.id).await?.unwrap().jev_key.is_none());

    Ok(())
}

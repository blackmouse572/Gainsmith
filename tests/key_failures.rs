mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated};
use app::models::{Card, FixAiKeyCard, Message, Status, User};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use support::onboarded_member;

/// The key `onboarded_member` connects with.
const SAVED_KEY: &str = "sk-or-v1-test-key-7f3a";
const NEW_KEY: &str = "sk-or-v1-5d21aa09e7c4b3f19c0e";
const QUESTION: &str = "what should I eat tonight?";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn ask(app: &Application, member: &User) -> laravel::Result<Message> {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(vec![("text", QUESTION.to_owned())])
        .await
        .assert_redirect_to("/");

    Ok(Message::first_where(Message::text.eq(QUESTION))
        .await?
        .expect("member message"))
}

async fn replies_to(message: &Message) -> laravel::Result<Vec<Message>> {
    Message::query()
        .filter(Message::reply_to_id.eq(message.id))
        .order_by(Message::id.asc())
        .get()
        .await
}

fn fix_card(reply: &Message) -> FixAiKeyCard {
    match &reply.cards[0] {
        Card::FixAiKey(card) => card.clone(),
        other => panic!("expected a Fix your AI key Card, got {other:?}"),
    }
}

async fn replace_key(app: &Application, member: &User, key: &str) -> TestResponse {
    app.put("/ai/key")
        .acting_as(member)
        .from("/settings/ai")
        .form(vec![
            ("provider", "open_router".to_owned()),
            ("api_key", key.to_owned()),
        ])
        .await
}

#[laravel::test]
async fn a_rejected_key_keeps_the_message_and_shows_the_fix_card(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().rejecting(SAVED_KEY));
    let member = onboarded_member().await?;

    let asked = ask(&app, &member).await?;

    let asked = Message::find_or_fail(asked.id).await?;
    assert_eq!(asked.status, Status::Failed);
    assert!(asked.awaiting_key);
    let replies = replies_to(&asked).await?;
    assert_eq!(replies.len(), 1);
    let card = fix_card(&replies[0]);
    assert_eq!(card.title, "OpenRouter rejected your key");
    assert_eq!(card.message_id, asked.id);

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "fix_ai_key")
        .equals("messages.1.cards.0.title", "OpenRouter rejected your key")
        .equals("messages.1.cards.0.fixed", false);

    Ok(())
}

#[laravel::test]
async fn running_out_of_credit_shows_the_fix_card(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().out_of_credit(SAVED_KEY));
    let member = onboarded_member().await?;

    let asked = ask(&app, &member).await?;

    let card = fix_card(&replies_to(&asked).await?[0]);
    assert_eq!(card.title, "OpenRouter says your credit has run out");
    assert!(Message::find_or_fail(asked.id).await?.awaiting_key);

    Ok(())
}

#[laravel::test]
async fn the_message_is_retried_once_a_working_key_is_saved(app: Application) -> laravel::Result<()> {
    let reply = Generated {
        text: "Rice, eggs and a banana shake.".into(),
        ..Generated::default()
    };
    fake_ai(
        &app,
        FakeAi::new()
            .rejecting(SAVED_KEY)
            .decides("question", 0.95)
            .replies(reply),
    );
    let member = onboarded_member().await?;
    let asked = ask(&app, &member).await?;

    replace_key(&app, &member, NEW_KEY)
        .await
        .assert_redirect_to("/settings/ai");

    let asked = Message::find_or_fail(asked.id).await?;
    assert_eq!(asked.status, Status::Done);
    assert!(!asked.awaiting_key);
    let replies = replies_to(&asked).await?;
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[1].text, "Rice, eggs and a banana shake.");

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.type", "fix_ai_key")
        .equals("messages.1.cards.0.fixed", true)
        .equals("messages.2.text", "Rice, eggs and a banana shake.");

    Ok(())
}

#[laravel::test]
async fn a_key_that_fails_its_test_retries_nothing(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().rejecting(SAVED_KEY).rejecting(NEW_KEY));
    let member = onboarded_member().await?;
    let asked = ask(&app, &member).await?;

    replace_key(&app, &member, NEW_KEY)
        .await
        .assert_redirect_to("/settings/ai");

    assert!(Message::find_or_fail(asked.id).await?.awaiting_key);
    assert_eq!(replies_to(&asked).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_passing_connection_test_retries_the_message(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("small_talk", 0.95));
    let member = onboarded_member().await?;
    let mut asked = ask(&app, &member).await?;
    // As if the first attempt had hit an empty account that the Member has since topped up.
    laravel::model::update!(asked {
        awaiting_key: true,
        status: Status::Failed
    })
    .await?;
    let calls_before = ai.calls().len();

    app.post("/ai/check")
        .acting_as(&member)
        .from("/settings/ai")
        .await
        .assert_redirect_to("/settings/ai");

    assert!(ai.calls().len() > calls_before + 1, "check, then the retried message");
    let asked = Message::find_or_fail(asked.id).await?;
    assert_eq!(asked.status, Status::Done);
    assert!(!asked.awaiting_key);

    Ok(())
}

mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi};
use app::models::{Author, Message, ShortcutKey, Status, User, WeighIn};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

const MESSAGES: &str = "/api/thread/messages";

fn fake_ai(app: &Application) {
    app.swap_as(Arc::new(FakeAi::new()) as Arc<dyn AiClient>);
}

async fn weigh_ins_of(member: &User) -> laravel::Result<u64> {
    Ok(WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await? as u64)
}

#[laravel::test]
async fn a_shortcut_logs_to_the_thread_and_gets_the_reply_as_text(app: Application) -> laravel::Result<()> {
    fake_ai(&app);
    let member = onboarded_member().await?;
    let key = ShortcutKey::issue(member.id).await?;

    app.post(MESSAGES)
        .token(&key)
        .json(json!({ "text": " 62.3 " }))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/plain")
        .assert_see("Logged 62.3 kg.");

    assert_eq!(weigh_ins_of(&member).await?, 2);
    let message = Message::first_where(Message::text.eq("62.3"))
        .await?
        .expect("a message");
    assert_eq!((message.user_id, message.author), (member.id, Author::Member));
    assert!(ShortcutKey::of(member.id).await?.expect("a key").last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_message_that_steers_a_reply_gets_that_reply(app: Application) -> laravel::Result<()> {
    fake_ai(&app);
    let member = onboarded_member().await?;
    let key = ShortcutKey::issue(member.id).await?;
    let running = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text: "two eggs",
        status: Status::Pending,
    })
    .await?;

    let app = &app;
    let (response, answered) = tokio::join!(
        async {
            app.post(MESSAGES)
                .token(&key)
                .json(json!({ "text": "and toast" }))
                .await
        },
        async {
            laravel::task::sleep(200.milliseconds()).await;
            let mut steer = Message::first_where(Message::text.eq("and toast"))
                .await?
                .expect("a steer");
            assert_eq!(steer.steers_id, Some(running.id));
            laravel::model::update!(steer { status: Status::Done }).await?;
            create!(Message {
                user_id: member.id,
                author: Author::Agent,
                text: "Logged eggs and toast.",
                status: Status::Done,
                reply_to_id: Some(running.id),
            })
            .await
        }
    );
    answered?;
    response.assert_ok().assert_see("Logged eggs and toast.");

    Ok(())
}

#[laravel::test]
async fn an_empty_dictation_logs_nothing(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let key = ShortcutKey::issue(member.id).await?;

    app.post(MESSAGES)
        .token(&key)
        .json(json!({ "text": "" }))
        .await
        .assert_status(422)
        .assert_see("nothing was logged");
    assert_eq!(Message::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_shortcut_needs_a_current_key(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let old = ShortcutKey::issue(member.id).await?;
    let current = ShortcutKey::issue(member.id).await?;

    app.post(MESSAGES)
        .json(json!({ "text": "62.3" }))
        .await
        .assert_unauthorized();
    app.post(MESSAGES)
        .token(&old)
        .json(json!({ "text": "62.3" }))
        .await
        .assert_unauthorized();

    app.delete("/settings/shortcut")
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/shortcut");
    assert!(ShortcutKey::matching(&current).await?.is_none());
    assert_eq!(weigh_ins_of(&member).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_member_still_onboarding_is_sent_to_the_app(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let key = ShortcutKey::issue(member.id).await?;

    app.post(MESSAGES)
        .token(&key)
        .json(json!({ "text": "62.3" }))
        .await
        .assert_status(409)
        .assert_see("finish setting up");

    Ok(())
}

#[laravel::test]
async fn settings_shows_a_new_key_once(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    let made = app.post("/settings/shortcut").acting_as(&member).await;
    made.assert_redirect_to("/settings/shortcut");
    let saved = ShortcutKey::of(member.id).await?.expect("a key");

    let page = app
        .get("/settings/shortcut")
        .acting_as(&member)
        .with_cookies_from(&made)
        .await;
    let again = app
        .get("/settings/shortcut")
        .acting_as(&member)
        .with_cookies_from(&page)
        .await;
    let page = page.assert_ok().assert_inertia();
    page.component("settings/Shortcut")
        .equals("key_info.key_last4", saved.key_last4.as_str());
    let shown = page.prop("new_key").and_then(|key| key.as_str()).map(str::to_owned);
    let shown = shown.expect("the new key");
    assert_eq!(ShortcutKey::matching(&shown).await?.expect("the same key").id, saved.id);
    assert!(page.prop("key_info.key_hash").is_none(), "the hash stays on the server");

    again.assert_inertia().equals("new_key", json!(null));

    Ok(())
}

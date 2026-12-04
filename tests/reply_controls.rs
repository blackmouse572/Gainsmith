mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated};
use app::jobs::ProcessMessage;
use app::models::{Author, Message, Status, User, WeighIn};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn send(app: &Application, member: &User, text: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", text)])
        .await
        .assert_redirect_to("/");
}

/// A Member message the agent is still working on, as the queue leaves it while a reply is written.
async fn running(member: &User, text: &str) -> laravel::Result<Message> {
    create!(Message {
        user_id: member.id,
        author: Author::Member,
        text,
        status: Status::Pending,
    })
    .await
}

async fn message(text: &str) -> laravel::Result<Message> {
    Ok(Message::first_where(Message::text.eq(text)).await?.expect("message"))
}

async fn replies_to(message: &Message) -> laravel::Result<Vec<Message>> {
    Message::query().filter(Message::reply_to_id.eq(message.id)).get().await
}

async fn weigh_ins_of(member: &User) -> laravel::Result<usize> {
    Ok(WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .get()
        .await?
        .len())
}

fn answering(text: &str) -> FakeAi {
    FakeAi::new().decides("question", 0.95).replies(Generated {
        text: text.into(),
        ..Generated::default()
    })
}

#[laravel::test]
async fn a_message_sent_while_the_agent_works_steers_that_reply(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, answering("Rice has about 4 g of protein per 100 g."));
    let member = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;

    send(&app, &member, "per 100 grams please").await;

    let steer = message("per 100 grams please").await?;
    assert_eq!(steer.steers_id, Some(asked.id));
    assert_eq!(steer.status, Status::Pending);
    assert!(ai.calls().is_empty(), "a steering message is not queued on its own");

    ProcessMessage { message: asked.clone() }.dispatch().await?;

    let read = format!("{:?}", ai.generations());
    assert!(
        read.contains("how much protein is in rice?\\nper 100 grams please"),
        "{read}"
    );
    assert_eq!(message("per 100 grams please").await?.status, Status::Done);
    assert!(replies_to(&steer).await?.is_empty());
    let replies = replies_to(&asked).await?;
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].text, "Rice has about 4 g of protein per 100 g.");

    Ok(())
}

#[laravel::test]
async fn photos_and_answers_never_steer(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;

    app.post("/thread/messages")
        .acting_as(&member)
        .from("/")
        .form([
            ("text", "My weight".to_owned()),
            ("intent", "weigh_in".to_owned()),
            ("about_id", asked.id.to_string()),
        ])
        .await
        .assert_redirect_to("/");

    assert_eq!(message("My weight").await?.steers_id, None);

    Ok(())
}

#[laravel::test]
async fn a_steering_message_left_when_the_reply_ends_runs_on_its_own(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;
    send(&app, &member, "62.3").await;

    ProcessMessage { message: asked }.give_up().await?;

    let steer = message("62.3").await?;
    assert_eq!(steer.steers_id, None);
    assert_eq!(steer.status, Status::Done);
    assert_eq!(replies_to(&steer).await?.len(), 1);
    assert_eq!(weigh_ins_of(&member).await?, 2);

    Ok(())
}

#[laravel::test]
async fn stop_ends_the_reply_and_the_messages_steering_it(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, answering("Never sent."));
    let member = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;
    send(&app, &member, "per 100 grams please").await;

    app.post(format!("/messages/{}/stop", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");
    ProcessMessage { message: asked.clone() }.dispatch().await?;

    assert_eq!(message("how much protein is in rice?").await?.status, Status::Stopped);
    assert_eq!(message("per 100 grams please").await?.status, Status::Stopped);
    assert!(replies_to(&asked).await?.is_empty());
    assert!(ai.calls().is_empty());

    Ok(())
}

#[laravel::test]
async fn only_the_member_can_stop_their_reply(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let other = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;

    app.post(format!("/messages/{}/stop", asked.id))
        .acting_as(&other)
        .from("/")
        .await
        .assert_not_found();

    assert_eq!(message("how much protein is in rice?").await?.status, Status::Pending);

    Ok(())
}

#[laravel::test]
async fn retry_answers_a_failed_message_again(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let asked = running(&member, "62.3").await?;
    ProcessMessage { message: asked.clone() }.give_up().await?;
    assert_eq!(replies_to(&asked).await?[0].status, Status::Failed);

    app.post(format!("/messages/{}/retry", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(message("62.3").await?.status, Status::Done);
    let replies = replies_to(&asked).await?;
    assert_eq!(replies.len(), 1, "the failed reply is replaced");
    assert_eq!(replies[0].status, Status::Done);
    assert_eq!(weigh_ins_of(&member).await?, 2);

    Ok(())
}

#[laravel::test]
async fn retry_runs_a_stopped_reply_with_its_steering_messages(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, answering("About 2.7 g per 100 g of cooked rice."));
    let member = onboarded_member().await?;
    let asked = running(&member, "how much protein is in rice?").await?;
    send(&app, &member, "per 100 grams please").await;
    app.post(format!("/messages/{}/stop", asked.id))
        .acting_as(&member)
        .from("/")
        .await;

    app.post(format!("/messages/{}/retry", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    let read = format!("{:?}", ai.generations());
    assert!(read.contains("per 100 grams please"), "{read}");
    assert_eq!(
        replies_to(&asked).await?[0].text,
        "About 2.7 g per 100 g of cooked rice."
    );

    Ok(())
}

#[laravel::test]
async fn retry_never_logs_an_entry_twice(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    send(&app, &member, "62.3").await;
    let asked = message("62.3").await?;

    app.post(format!("/messages/{}/retry", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_invalid(&["retry"]);

    assert_eq!(weigh_ins_of(&member).await?, 2);
    assert_eq!(replies_to(&asked).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_member_reacts_to_a_reply_with_an_emoji(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    send(&app, &member, "62.3").await;
    let reply = replies_to(&message("62.3").await?).await?.remove(0);

    app.put(format!("/messages/{}/reaction", reply.id))
        .acting_as(&member)
        .from("/")
        .form([("emoji", "💪")])
        .await
        .assert_redirect_to("/");
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.reaction", "💪")
        .equals("composer.reactions.3", "💪");

    app.put(format!("/messages/{}/reaction", reply.id))
        .acting_as(&member)
        .from("/")
        .form([("emoji", "🍕")])
        .await
        .assert_invalid(&["emoji"]);

    app.put(format!("/messages/{}/reaction", reply.id))
        .acting_as(&member)
        .from("/")
        .form([("emoji", "")])
        .await
        .assert_redirect_to("/");
    assert_eq!(Message::find_or_fail(reply.id).await?.reaction, None);

    Ok(())
}

#[laravel::test]
async fn the_agent_reacts_to_what_it_logged(app: Application) -> laravel::Result<()> {
    fake_ai(&app, answering("Rice has about 4 g of protein per 100 g."));
    let member = onboarded_member().await?;

    send(&app, &member, "62.3").await;
    send(&app, &member, "how much protein is in rice?").await;

    assert_eq!(message("62.3").await?.reaction.as_deref(), Some("👍"));
    assert_eq!(message("how much protein is in rice?").await?.reaction, None);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.0.reaction", "👍");

    Ok(())
}

#[laravel::test]
async fn the_member_reacts_only_to_the_agent(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    send(&app, &member, "62.3").await;

    app.put(format!("/messages/{}/reaction", message("62.3").await?.id))
        .acting_as(&member)
        .from("/")
        .form([("emoji", "💪")])
        .await
        .assert_not_found();

    assert_eq!(message("62.3").await?.reaction.as_deref(), Some("👍"));

    Ok(())
}

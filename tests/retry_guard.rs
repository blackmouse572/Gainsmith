//! Retry refuses a reply that logged an Entry, whatever its status, but not one that only saved a Memory.

mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi};
use app::jobs::ProcessMessage;
use app::models::{Activity, Author, Message, Status, Subject, User};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

async fn failed_with(member: &User, text: &str, subject_type: Subject) -> laravel::Result<Message> {
    let asked = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text,
        status: Status::Pending,
    })
    .await?;
    create!(Activity {
        user_id: member.id,
        message_id: Some(asked.id),
        subject_type,
        subject_id: 1,
        summary: "Saved before the reply failed",
    })
    .await?;
    ProcessMessage { message: asked.clone() }.give_up().await?;

    Ok(asked)
}

#[laravel::test]
async fn a_failed_reply_that_only_remembered_something_can_be_retried(app: Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(FakeAi::new()) as Arc<dyn AiClient>);
    let member = onboarded_member().await?;
    let asked = failed_with(&member, "I'm vegetarian, what's for dinner?", Subject::Memory).await?;

    app.post(format!("/messages/{}/retry", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn a_failed_reply_that_logged_an_entry_cannot_be_retried(app: Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(FakeAi::new()) as Arc<dyn AiClient>);
    let member = onboarded_member().await?;
    let asked = failed_with(&member, "62.3", Subject::WeighIn).await?;

    app.post(format!("/messages/{}/retry", asked.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_invalid(&["retry"]);

    Ok(())
}

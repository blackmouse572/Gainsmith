mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall};
use app::models::{Card, Memory, MemorySource, Message, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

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

fn remembers(facts: &[&str]) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "remember".into(),
            arguments: json!({ "facts": facts }),
        }],
        ..Generated::default()
    }
}

fn says(text: &str) -> Generated {
    Generated {
        text: text.into(),
        ..Generated::default()
    }
}

async fn reply_to(message_text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(message_text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

async fn texts(member: &User) -> laravel::Result<Vec<String>> {
    Ok(Memory::of(member.id)
        .await?
        .into_iter()
        .map(|memory| memory.text)
        .collect())
}

/// The system prompt of the latest reply the main model wrote.
fn last_system(ai: &FakeAi) -> String {
    ai.generations().last().expect("a generation").system.clone()
}

#[laravel::test]
async fn a_stated_fact_becomes_a_memory_with_a_remembered_note(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .decides("memory", 0.9)
            .replies(remembers(&["Doesn't eat beef"]))
            .replies(says("Got it, no beef. Chicken and fish it is.")),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "I don't eat beef").await;

    let memory = Memory::first_where(Memory::user_id.eq(member.id))
        .await?
        .expect("the fact was remembered");
    assert_eq!(
        (memory.text.as_str(), memory.source),
        ("Doesn't eat beef", MemorySource::Thread)
    );

    let reply = reply_to("I don't eat beef").await?;
    assert_eq!(reply.text, "Got it, no beef. Chicken and fish it is.");
    let [Card::Remembered(card)] = reply.cards.as_slice() else {
        panic!("expected a Remembered note, got {:?}", reply.cards);
    };
    assert_eq!((card.memory_id, card.text.as_str()), (memory.id, "Doesn't eat beef"));
    assert!(
        last_system(&ai).contains("- Doesn't eat beef"),
        "the reply already knows the new Memory"
    );

    app.get("/")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Thread")
        .equals("messages.1.cards.0.type", "remembered")
        .equals("messages.1.cards.0.text", "Doesn't eat beef")
        .has_count("context.memories", 1);

    Ok(())
}

#[laravel::test]
async fn small_talk_is_not_remembered(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .decides("nothing", 0.97)
            .replies(says("Morning!")),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "good morning coach").await;

    assert!(Memory::of(member.id).await?.is_empty());
    assert!(reply_to("good morning coach").await?.cards.is_empty());
    assert!(
        !ai.calls().iter().any(|call| matches!(call, FakeCall::Generate { .. })),
        "nothing to word when nothing is remembered"
    );

    Ok(())
}

#[laravel::test]
async fn an_unsure_decision_remembers_nothing(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .decides("memory", 0.6)
            .decides("memory", 0.55)
            .replies(says("Sounds like a busy week.")),
    );
    let member = onboarded_member().await?;

    send(&app, &member, "might skip the gym this week, not sure").await;

    let memory_decisions = ai
        .calls()
        .into_iter()
        .filter(|call| matches!(call, FakeCall::Decide { question, .. } if question.contains("lasting fact")))
        .count();
    assert_eq!(memory_decisions, 2, "the main model gets a second look");
    assert!(Memory::of(member.id).await?.is_empty(), "a Memory is never a guess");

    Ok(())
}

#[laravel::test]
async fn known_facts_are_not_saved_twice(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.9)
            .decides("memory", 0.9)
            .replies(remembers(&["doesn't eat beef ", "Allergic to peanuts"])),
    );
    let member = onboarded_member().await?;
    create!(Memory::factory() { user_id: member.id, text: "Doesn't eat beef" }).await?;

    send(&app, &member, "no beef and no peanuts please, I'm allergic to peanuts").await;

    assert_eq!(texts(&member).await?, ["Allergic to peanuts", "Doesn't eat beef"]);
    assert!(
        ai.generations()[0].system.contains("- Doesn't eat beef"),
        "the main model sees what is already known"
    );
    let reply = reply_to("no beef and no peanuts please, I'm allergic to peanuts").await?;
    assert!(matches!(reply.cards.as_slice(), [Card::Remembered(card)] if card.text == "Allergic to peanuts"));

    Ok(())
}

#[laravel::test]
async fn editing_or_deleting_a_memory_changes_later_replies(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.9)
            .decides("nothing", 0.9)
            .decides("question", 0.9),
    );
    let member = onboarded_member().await?;
    let memory = create!(Memory::factory() { user_id: member.id, text: "PT says no deadlifts this month" }).await?;
    let someone_else = User::factory().create().await?;
    create!(Memory::factory() { user_id: someone_else.id, text: "Allergic to peanuts" }).await?;

    app.put(format!("/memories/{}", memory.id))
        .acting_as(&member)
        .from("/context")
        .form([("text", "PT says no deadlifts until January")])
        .await
        .assert_redirect_to("/context");
    send(&app, &member, "what should I train today?").await;

    let system = last_system(&ai);
    assert!(system.contains("- PT says no deadlifts until January"), "{system}");
    assert!(!system.contains("this month"));
    assert!(!system.contains("peanuts"), "only the Member's own Memories");

    app.delete(format!("/memories/{}", memory.id))
        .acting_as(&member)
        .from("/context")
        .await
        .assert_redirect_to("/context");
    send(&app, &member, "and tomorrow?").await;

    assert!(!last_system(&ai).contains("deadlifts"));

    Ok(())
}

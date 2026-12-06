mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, JEV, Provider};
use app::jobs::ProcessMessage;
use app::models::{Activity, AiConnection, Author, Card, Intent, Message, Status, User, WeighIn};
use laravel::broadcast;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use support::onboarded_member;

const MAIN_MODEL: &str = "anthropic/claude-sonnet-4.5";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn send(app: &Application, member: &User, form: &[(&str, String)]) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(form.to_vec())
        .await
        .assert_redirect_to("/");
}

fn text(text: &str) -> Vec<(&'static str, String)> {
    vec![("text", text.into())]
}

async fn reply_to(message_text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(message_text))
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

/// The models asked what a message is about, in order.
fn decisions(ai: &FakeAi) -> Vec<String> {
    ai.calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Decide { model, question, .. } if question == "What is the Member's message about?" => {
                Some(model)
            }
            _ => None,
        })
        .collect()
}

#[laravel::test]
async fn a_bare_number_becomes_a_weigh_in_on_the_right_day(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new());
    let broadcasts = broadcast::fake();
    let member = onboarded_member().await?;
    // 02:30 on Thursday in Ho Chi Minh City still counts for Wednesday...
    app.travel_to("2026-12-02T19:30:00Z".parse::<Timestamp>()?);

    send(&app, &member, &text("62.3")).await;

    assert_eq!(weigh_ins_of(&member).await?, [58.5, 62.3]);
    assert!(ai.calls().is_empty(), "plain matching needs no model");

    let reply = reply_to("62.3").await?;
    assert_eq!(reply.author, Author::Agent);
    assert_eq!(reply.status, Status::Done);
    assert!(reply.text.starts_with("Logged 62.3 kg."), "{}", reply.text);
    assert!(reply.text.contains("counts for Wednesday"), "{}", reply.text);
    let Card::WeighIn(card) = &reply.cards[0] else {
        panic!("expected a Weigh-in Card, got {:?}", reply.cards);
    };
    assert_eq!(card.day.to_string(), "2026-12-02");
    assert_eq!(card.time, "02:30");
    assert_eq!(card.change_week, Some(3.8));

    let activity = Activity::find_or_fail(card.activity_id).await?;
    let asked = Message::first_where(Message::text.eq("62.3")).await?.unwrap();
    assert_eq!(activity.message_id, Some(asked.id));
    assert_eq!(asked.status, Status::Done);

    let updates = broadcasts.broadcast_named("thread.updated");
    assert_eq!(updates[0].channels, [format!("private-members.{}", member.id)]);

    app.get("/")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Thread")
        .has_count("messages", 2)
        .equals("messages.0.text", "62.3")
        .equals("messages.1.cards.0.type", "weigh_in")
        .equals("messages.1.cards.0.weight_kg", 62.3)
        .equals("messages.1.cards.0.undone", false)
        .equals("composer.model", MAIN_MODEL)
        .equals("composer.channel", format!("members.{}", member.id))
        .equals("composer.time_zone", "Asia/Ho_Chi_Minh");

    Ok(())
}

#[laravel::test]
async fn undo_removes_the_weigh_in_and_marks_its_activity_undone(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    send(&app, &member, &text("62.3")).await;
    let Card::WeighIn(card) = reply_to("62.3").await?.cards[0].clone() else {
        panic!("expected a Weigh-in Card");
    };

    app.post(format!("/activity/{}/undo", card.activity_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert_eq!(weigh_ins_of(&member).await?, [58.5]);
    assert!(Activity::find_or_fail(card.activity_id).await?.is_undone());
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.undone", true);

    Ok(())
}

#[laravel::test]
async fn a_confident_decision_skips_the_main_model(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("weigh_in", 0.92));
    let member = onboarded_member().await?;

    send(&app, &member, &text("weighed 61,8 this morning")).await;

    assert_eq!(decisions(&ai), [JEV]);
    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);

    Ok(())
}

#[laravel::test]
async fn a_low_confidence_decision_cascades_to_the_main_model(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.5).decides("weigh_in", 0.9));
    let member = onboarded_member().await?;

    send(&app, &member, &text("61.8 after the gym")).await;

    assert_eq!(decisions(&ai), [JEV, MAIN_MODEL]);
    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);

    Ok(())
}

#[laravel::test]
async fn when_both_models_are_unsure_the_agent_asks_one_question(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.5).refuses());
    let member = onboarded_member().await?;

    send(&app, &member, &text("61.8 after the gym")).await;

    assert_eq!(decisions(&ai), [JEV, MAIN_MODEL]);
    assert_eq!(weigh_ins_of(&member).await?, [58.5]);
    let asked = Message::first_where(Message::text.eq("61.8 after the gym"))
        .await?
        .unwrap();
    let Card::Question(question) = &reply_to("61.8 after the gym").await?.cards[0] else {
        panic!("expected a Question Card");
    };
    assert_eq!(question.about_id, asked.id);
    assert_eq!(question.options[0].intent, Intent::Meal);
    assert!(question.options.len() <= 3);

    send(
        &app,
        &member,
        &[
            ("text", "My weight".into()),
            ("intent", "weigh_in".into()),
            ("about_id", asked.id.to_string()),
        ],
    )
    .await;

    assert_eq!(weigh_ins_of(&member).await?, [58.5, 61.8]);
    assert_eq!(decisions(&ai).len(), 2, "an answered question needs no new decision");

    Ok(())
}

#[laravel::test]
async fn without_jev_the_main_model_decides_once(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.4));
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.unwrap();
    update!(connection {
        provider: Provider::DeepSeek,
        decision_model: Some("deepseek-chat"),
        main_model: Some("deepseek-chat")
    })
    .await?;

    send(&app, &member, &text("61.8 after the gym")).await;

    assert_eq!(decisions(&ai), ["deepseek-chat"]);
    assert!(matches!(
        reply_to("61.8 after the gym").await?.cards[0],
        Card::Question(_)
    ));

    Ok(())
}

#[laravel::test]
async fn small_talk_streams_the_main_models_reply(app: Application) -> laravel::Result<()> {
    let reply = Generated {
        text: "Morning! Ready for breakfast?".into(),
        ..Generated::default()
    };
    let ai = fake_ai(&app, FakeAi::new().decides("small_talk", 0.95).replies(reply));
    let broadcasts = broadcast::fake();
    let member = onboarded_member().await?;

    send(&app, &member, &text("good morning coach")).await;

    assert!(ai.calls().contains(&FakeCall::Stream {
        model: MAIN_MODEL.into()
    }));
    let deltas = broadcasts.broadcast_named("reply.delta");
    assert_eq!(deltas.len(), 4);
    assert_eq!(deltas[0].payload["text"], "Morning! ");
    assert_eq!(
        reply_to("good morning coach").await?.text,
        "Morning! Ready for breakfast?"
    );

    Ok(())
}

#[laravel::test]
async fn small_talk_knows_where_the_member_stands(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("small_talk", 0.95));
    let member = onboarded_member().await?;

    send(&app, &member, &text("so tired today bro")).await;

    let system = ai.generations().pop().expect("a generation").system;
    assert!(
        system.contains("0 of 2,800 kcal and 0 of 110 g protein eaten"),
        "{system}"
    );
    assert!(system.contains("Last Weigh-in: 58.5 kg"), "{system}");
    assert!(system.contains("This reply logs nothing"), "{system}");
    assert!(system.contains("where the Member is. A Day runs from 4 AM"), "{system}");

    Ok(())
}

#[laravel::test]
async fn a_question_reads_the_conversation_before_it(app: Application) -> laravel::Result<()> {
    let greeting = Generated {
        text: "Morning! Ready for breakfast?".into(),
        ..Generated::default()
    };
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(greeting)
            .decides("question", 0.95),
    );
    let mut member = onboarded_member().await?;
    update!(member { remembers: false }).await?;

    send(&app, &member, &text("good morning coach")).await;
    send(&app, &member, &text("what should breakfast have then?")).await;

    let said: Vec<String> = ai
        .generations()
        .last()
        .expect("a generation")
        .messages
        .iter()
        .map(|message| message.text.clone())
        .collect();
    assert_eq!(
        said,
        [
            "good morning coach",
            "Morning! Ready for breakfast?",
            "what should breakfast have then?"
        ]
    );

    Ok(())
}

#[laravel::test]
async fn an_unsure_reading_asks_while_a_likely_reading_would_log(app: Application) -> laravel::Result<()> {
    // The fake shares what's left over the other intents, so a Check-in and a correction are next most likely.
    let ai = fake_ai(&app, FakeAi::new().decides("question", 0.5).decides("question", 0.5));
    let member = onboarded_member().await?;

    send(&app, &member, &text("is creatine worth it")).await;

    assert_eq!(decisions(&ai), [JEV, MAIN_MODEL]);
    let Card::Question(question) = &reply_to("is creatine worth it").await?.cards[0] else {
        panic!("expected a Question Card");
    };
    assert_eq!(question.options[0].intent, Intent::Question);

    Ok(())
}

#[laravel::test]
async fn a_weigh_in_says_whether_the_trend_is_heading_up(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    // Both start from the 58.5 kg onboarding Weigh-in.
    let gaining = onboarded_member().await?;
    let losing = onboarded_member().await?;
    // 10:00 in Ho Chi Minh City, after onboarding and well past the 4 AM Day boundary.
    app.travel_to("2027-01-04T03:00:00Z".parse::<Timestamp>()?);

    send(&app, &gaining, &text("61.8")).await;
    send(&app, &losing, &text("57.9")).await;

    assert_eq!(
        reply_to("61.8").await?.text,
        "Logged 61.8 kg. That's +3.3 kg this week. Heading the right way, keep it rolling."
    );
    assert_eq!(
        reply_to("57.9").await?.text,
        "Logged 57.9 kg. That's -0.6 kg this week. The scale isn't moving up yet; about 200 kcal more a day \
         usually gets it going."
    );

    Ok(())
}

#[laravel::test]
async fn another_members_messages_and_entries_are_not_found(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let owner = onboarded_member().await?;
    let stranger = onboarded_member().await?;
    send(&app, &owner, &text("62.3")).await;
    let asked = Message::first_where(Message::text.eq("62.3")).await?.unwrap();
    let Card::WeighIn(card) = reply_to("62.3").await?.cards[0].clone() else {
        panic!("expected a Weigh-in Card");
    };

    app.post(format!("/activity/{}/undo", card.activity_id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post("/thread/messages")
        .acting_as(&stranger)
        .form([
            ("text", "My weight".to_string()),
            ("intent", "weigh_in".into()),
            ("about_id", asked.id.to_string()),
        ])
        .await
        .assert_not_found();

    assert_eq!(weigh_ins_of(&owner).await?, [58.5, 62.3]);
    app.get("/")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .has_count("messages", 0);

    Ok(())
}

#[laravel::test]
async fn messages_need_text(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    app.post("/thread/messages")
        .acting_as(&member)
        .from("/")
        .form([("text", "  ")])
        .await
        .assert_redirect_back_with_errors(&["text"]);
    assert_eq!(Message::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_message_the_job_gives_up_on_shows_a_failed_reply(_app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let message = create!(Message {
        user_id: member.id,
        author: Author::Member,
        text: "2 bowls of rice and pork",
        status: Status::Pending,
    })
    .await?;

    ProcessMessage { message }.give_up().await?;

    let asked = Message::first_where(Message::text.eq("2 bowls of rice and pork"))
        .await?
        .expect("member message");
    assert_eq!(asked.status, Status::Failed);
    let reply = reply_to("2 bowls of rice and pork").await?;
    assert_eq!(reply.author, Author::Agent);
    assert_eq!(reply.status, Status::Failed);

    Ok(())
}

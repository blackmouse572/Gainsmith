//! The conversation agent (ADR 0004): small talk and questions for Members who turn on `converses`, answered by
//! one tool loop that can look things up and log Meals and Weigh-ins.

mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, Role, ToolCall, Usage};
use app::models::{AiUsage, Card, Meal, Message, Status, Units, User, WeighIn};
use laravel::broadcast;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::Value;

use support::onboarded_member;

const MAIN_MODEL: &str = "anthropic/claude-sonnet-4.5";
/// The key `onboarded_member` connects with.
const SAVED_KEY: &str = "sk-or-v1-test-key-7f3a";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn conversing_member() -> laravel::Result<User> {
    let mut member = onboarded_member().await?;
    update!(member {
        converses: true,
        remembers: false
    })
    .await?;

    Ok(member)
}

async fn send(app: &Application, member: &User, form: &[(&str, &str)]) {
    let form: Vec<(&str, String)> = form.iter().map(|(key, value)| (*key, (*value).to_owned())).collect();
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(form)
        .await
        .assert_redirect_to("/");
}

async fn asked(text: &str) -> laravel::Result<Message> {
    Ok(Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message"))
}

async fn reply_to(text: &str) -> laravel::Result<Message> {
    let asked = asked(text).await?;

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

fn says(text: &str) -> Generated {
    Generated {
        text: text.into(),
        ..Generated::default()
    }
}

fn calls(name: &str, arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: name.into(),
            arguments,
        }],
        ..Generated::default()
    }
}

fn streamed(ai: &FakeAi) -> bool {
    ai.calls().iter().any(|call| matches!(call, FakeCall::Stream { .. }))
}

#[laravel::test]
async fn small_talk_goes_through_the_agent_with_where_the_member_stands(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(says("Morning! Breakfast first, then we train.")),
    );
    let broadcasts = broadcast::fake();
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "good morning coach")]).await;

    assert!(ai.calls().contains(&FakeCall::Generate {
        model: MAIN_MODEL.into(),
        images: 0
    }));
    assert!(!streamed(&ai));
    let generation = &ai.generations()[0];
    assert!(
        generation
            .system
            .contains("0 of 2,800 kcal and 0 of 110 g protein eaten"),
        "{}",
        generation.system
    );
    assert!(generation.system.contains("Last Weigh-in: 58.5 kg"));
    assert!(generation.system.contains("call log_meal"));
    assert!(!generation.system.contains("This reply logs nothing"));
    assert!(
        generation.system.contains("so the current Day is 20"),
        "{}",
        generation.system
    );
    let tools: Vec<&str> = generation.tools.iter().map(|tool| tool.name.as_str()).collect();
    assert!(tools.contains(&"log_meal") && tools.contains(&"log_weigh_in") && tools.contains(&"weigh_in_near"));
    assert!(generation.web_search, "an OpenRouter key searches the web");

    let reply = reply_to("good morning coach").await?;
    assert_eq!(reply.text, "Morning! Breakfast first, then we train.");
    assert_eq!(reply.status, Status::Done);
    assert!(reply.cards.is_empty());
    let deltas = broadcasts.broadcast_named("reply.delta");
    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].payload["text"], "Morning! Breakfast first, then we train.");

    Ok(())
}

#[laravel::test]
async fn a_meal_said_in_conversation_is_logged(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls(
                "log_meal",
                json!({
                    "slot": "breakfast",
                    "items": [{ "name": "bánh mì trứng", "amount": "2 loaves", "calories": 820, "protein_g": 28 }]
                }),
            ))
            .replies(says("Logged, solid start bro!")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "had 2 bánh mì trứng for breakfast")]).await;

    let meals = Meal::query().filter(Meal::user_id.eq(member.id)).get().await?;
    assert_eq!(meals.len(), 1);
    let items = meals[0].items().await?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "bánh mì trứng");
    assert_eq!(items[0].calories, 820);

    let reply = reply_to("had 2 bánh mì trứng for breakfast").await?;
    assert_eq!(reply.text, "Logged, solid start bro!");
    assert!(
        matches!(reply.cards[..], [Card::Meal(_), Card::Today(_)]),
        "{:?}",
        reply.cards
    );
    let asked = asked("had 2 bánh mì trứng for breakfast").await?;
    assert_eq!(asked.reaction.as_deref(), Some("👍"));

    let result = ai.generations()[1].messages.last().cloned().expect("the tool result");
    assert_eq!(result.role, Role::Tool);
    let result: Value = serde_json::from_str(&result.text)?;
    assert_eq!(result["kcal"], 820);
    assert_eq!(result["today"]["kcal"]["eaten"], 820);

    Ok(())
}

#[laravel::test]
async fn a_weigh_in_said_in_conversation_is_logged(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": "61.8", "unit": "kg" })))
            .replies(says("61.8, moving up!")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "stepped on the scale, 61.8 woo")]).await;

    let weights: Vec<f64> = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|weigh_in| weigh_in.weight_kg)
        .collect();
    assert_eq!(weights, [58.5, 61.8]);
    let reply = reply_to("stepped on the scale, 61.8 woo").await?;
    let [Card::WeighIn(card)] = &reply.cards[..] else {
        panic!("expected a Weigh-in Card, got {:?}", reply.cards);
    };
    assert_eq!(card.weight_kg, 61.8);

    Ok(())
}

#[laravel::test]
async fn a_question_reads_the_members_logs_through_a_tool(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .spends(Usage::tokens(900, 40))
            .decides("question", 0.95)
            .replies(calls("weigh_in_near", json!({ "day": "2026-12-01" })))
            .replies(says("You weighed 58.5 kg.")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "what did I weigh last week?")]).await;

    let generations = ai.generations();
    assert_eq!(generations.len(), 2);
    let result = generations[1].messages.last().expect("the tool result");
    assert_eq!(result.role, Role::Tool);
    assert!(result.text.contains("58.5"), "{}", result.text);
    assert_eq!(
        reply_to("what did I weigh last week?").await?.text,
        "You weighed 58.5 kg."
    );

    let asked = asked("what did I weigh last week?").await?;
    let spent = AiUsage::query()
        .filter(AiUsage::message_id.eq(asked.id))
        .filter(AiUsage::model.eq(MAIN_MODEL))
        .get()
        .await?;
    assert_eq!(spent.len(), 2, "one row per model call");

    Ok(())
}

#[laravel::test]
async fn running_out_of_credit_keeps_the_message_for_the_fixed_key(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().out_of_credit(SAVED_KEY));
    let member = conversing_member().await?;

    send(
        &app,
        &member,
        &[("text", "is creatine worth it"), ("intent", "question")],
    )
    .await;

    let asked = Message::find_or_fail(asked("is creatine worth it").await?.id).await?;
    assert!(asked.awaiting_key);
    assert_eq!(asked.status, Status::Failed);
    let reply = reply_to("is creatine worth it").await?;
    let [Card::FixAiKey(card)] = &reply.cards[..] else {
        panic!("expected a Fix your AI key Card, got {:?}", reply.cards);
    };
    assert_eq!(card.title, "OpenRouter says your credit has run out");

    Ok(())
}

#[laravel::test]
async fn the_agent_reads_the_thread_before_the_message(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(says("Morning! Ready for breakfast?"))
            .decides("question", 0.95)
            .replies(says("Eggs, rice and milk.")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "good morning coach")]).await;
    send(&app, &member, &[("text", "what should breakfast have then?")]).await;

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
async fn without_the_preference_small_talk_streams_as_before(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("small_talk", 0.95).replies(says("Morning!")),
    );
    let mut member = onboarded_member().await?;
    update!(member { remembers: false }).await?;

    send(&app, &member, &[("text", "good morning coach")]).await;

    assert!(streamed(&ai));
    assert!(ai.generations()[0].tools.is_empty());
    assert_eq!(reply_to("good morning coach").await?.text, "Morning!");

    Ok(())
}

#[laravel::test]
async fn an_unsure_reading_that_is_likeliest_talk_is_answered_not_asked(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.5)
            .decides("question", 0.5)
            .replies(says("Yes, 3–5 g a day is the best-studied supplement for strength.")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "is creatine worth it")]).await;

    let reply = reply_to("is creatine worth it").await?;
    assert!(!reply.cards.iter().any(|card| matches!(card, Card::Question(_))));
    assert_eq!(
        reply.text,
        "Yes, 3–5 g a day is the best-studied supplement for strength."
    );
    assert!(!ai.generations().is_empty());

    Ok(())
}

async fn weights_of(member: &User) -> laravel::Result<Vec<f64>> {
    Ok(WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|weigh_in| weigh_in.weight_kg)
        .collect())
}

#[laravel::test]
async fn an_imperial_members_pounds_are_converted_by_the_app(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": 180, "unit": "lb" })))
            .replies(says("180 lb, noted!")),
    );
    let mut member = conversing_member().await?;
    update!(member { units: Units::Imperial }).await?;

    send(&app, &member, &[("text", "weighed 180 lb this morning")]).await;

    assert_eq!(weights_of(&member).await?, [58.5, 81.65]);
    let generation = ai.generations().remove(0);
    let schema = &generation
        .tools
        .iter()
        .find(|tool| tool.name == "log_weigh_in")
        .expect("the tool")
        .parameters;
    assert_eq!(schema["properties"]["unit"]["enum"], json!(["kg", "lb"]));
    assert_eq!(schema["required"], json!(["weight", "unit"]));

    Ok(())
}

#[laravel::test]
async fn a_metric_members_kilograms_are_kept(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": 62.3, "unit": "kg" })))
            .replies(says("62.3, noted!")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "weighed 62.3 kg this morning")]).await;

    assert_eq!(weights_of(&member).await?, [58.5, 62.3]);

    Ok(())
}

#[laravel::test]
async fn a_weight_that_is_no_body_weight_goes_back_to_the_model(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": 600, "unit": "lb" })))
            .replies(says("That doesn't look like your weight, what was it?")),
    );
    let mut member = conversing_member().await?;
    update!(member { units: Units::Imperial }).await?;

    send(&app, &member, &[("text", "weighed 600 lb")]).await;

    assert_eq!(weights_of(&member).await?, [58.5]);
    let result = ai.generations()[1].messages.last().cloned().expect("the tool result");
    assert!(result.text.contains("isn't a body weight"), "{}", result.text);
    assert!(reply_to("weighed 600 lb").await?.cards.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_reply_that_fails_after_logging_keeps_its_cards_and_cannot_be_retried_into_a_second_log(
    app: Application,
) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls(
                "log_meal",
                json!({
                    "slot": "breakfast",
                    "items": [{ "name": "phở", "amount": "1 bowl", "calories": 500, "protein_g": 25 }]
                }),
            ))
            // The Day after the last one a date can name: this tool fails on the app's side.
            .replies(calls("weigh_in_near", json!({ "day": "9999-12-31" })))
            .replies(says("Logged your phở!")),
    );
    let member = conversing_member().await?;

    send(&app, &member, &[("text", "had a bowl of phở")]).await;

    let reply = reply_to("had a bowl of phở").await?;
    assert_eq!(reply.status, Status::Done);
    assert!(
        matches!(reply.cards[..], [Card::Meal(_), Card::Today(_)]),
        "{:?}",
        reply.cards
    );
    assert_eq!(Meal::query().filter(Meal::user_id.eq(member.id)).get().await?.len(), 1);

    for status in [Status::Failed, Status::Stopped] {
        let mut asked = asked("had a bowl of phở").await?;
        update!(asked { status }).await?;
        app.post(format!("/messages/{}/retry", asked.id))
            .acting_as(&member)
            .from("/")
            .await
            .assert_invalid(&["retry"]);
    }
    assert_eq!(Meal::query().filter(Meal::user_id.eq(member.id)).get().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn kilograms_a_stone_or_imperial_member_gives_are_not_read_as_pounds(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": 81.6, "unit": "kg" })))
            .replies(says("81.6 kg, noted!")),
    );
    let mut member = conversing_member().await?;
    update!(member { units: Units::Imperial }).await?;

    send(&app, &member, &[("text", "weighed 81.6 kg")]).await;

    assert_eq!(weights_of(&member).await?, [58.5, 81.6]);

    Ok(())
}

#[laravel::test]
async fn a_weight_without_its_unit_goes_back_to_the_model(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(calls("log_weigh_in", json!({ "weight": 70 })))
            .replies(says("Was that kg or lb?")),
    );
    let mut member = conversing_member().await?;
    update!(member { units: Units::Imperial }).await?;

    send(&app, &member, &[("text", "weighed in this morning, 70")]).await;

    assert_eq!(weights_of(&member).await?, [58.5]);
    let result = ai.generations()[1].messages.last().cloned().expect("the tool result");
    assert!(result.text.contains("its unit"), "{}", result.text);

    Ok(())
}

mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, JEV, Provider, ToolCall, Usage};
use app::models::{AiUsage, Author, Message, MonthOfUsage, Purpose, Status, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use support::onboarded_member;

const SONNET: &str = "anthropic/claude-sonnet-4.5";
const GEMINI: &str = "google/gemini-2.5-flash";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

async fn message_of(member: &User, text: &str) -> laravel::Result<Message> {
    create!(Message {
        user_id: member.id,
        author: Author::Member,
        text,
        status: Status::Done,
    })
    .await
}

async fn seed(member: &User, message: &Message, provider: Provider, model: &str, usage: Usage) -> laravel::Result<()> {
    AiUsage::record(member.id, Some(message.id), provider, model, Purpose::Message, usage).await
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

#[laravel::test]
async fn every_call_a_message_makes_records_its_tokens(app: Application) -> laravel::Result<()> {
    let reply = Generated {
        text: "Good morning! Ready to eat big today?".into(),
        ..Generated::default()
    };
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .replies(reply)
            .spends(Usage::tokens(800, 60)),
    );
    let member = onboarded_member().await?;

    app.post("/thread/messages")
        .acting_as(&member)
        .from("/")
        .form(vec![("text", "good morning".to_owned())])
        .await
        .assert_redirect_to("/");

    let asked = Message::first_where(Message::text.eq("good morning")).await?.unwrap();
    let calls = AiUsage::query()
        .filter(AiUsage::user_id.eq(member.id))
        .order_by(AiUsage::id.asc())
        .get()
        .await?;
    let models: Vec<&str> = calls.iter().map(|call| call.model.as_str()).collect();
    assert_eq!(
        models,
        [JEV, JEV, SONNET],
        "the intent decision, the Memory decision, then the streamed reply"
    );
    for call in &calls {
        assert_eq!(call.message_id, Some(asked.id));
        assert_eq!((call.input_tokens, call.output_tokens), (800, 60));
        assert_eq!(call.purpose, Purpose::Message);
    }

    Ok(())
}

fn says(text: &str) -> Generated {
    Generated {
        text: text.into(),
        ..Generated::default()
    }
}

fn calls(tool: &str, arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: tool.into(),
            arguments,
        }],
        ..Generated::default()
    }
}

/// Sends `text` and returns the models each recorded call used, after checking every call counts against it.
async fn models_spent_on(app: &Application, member: &User, text: &str) -> laravel::Result<Vec<String>> {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form(vec![("text", text.to_owned())])
        .await
        .assert_redirect_to("/");

    let asked = Message::first_where(Message::text.eq(text)).await?.unwrap();
    let calls = AiUsage::query()
        .filter(AiUsage::user_id.eq(member.id))
        .order_by(AiUsage::id.asc())
        .get()
        .await?;
    for call in &calls {
        assert_eq!(call.message_id, Some(asked.id));
    }

    Ok(calls.into_iter().map(|call| call.model).collect())
}

#[laravel::test]
async fn wording_a_memory_records_its_tokens(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("small_talk", 0.95)
            .decides("memory", 0.9)
            .replies(calls("remember", json!({ "facts": ["Doesn't eat beef"] })))
            .replies(says("Got it, no beef."))
            .spends(Usage::tokens(500, 40)),
    );
    let member = onboarded_member().await?;

    let models = models_spent_on(&app, &member, "I don't eat beef").await?;

    assert_eq!(
        models,
        [JEV, JEV, SONNET, SONNET],
        "the intent and Memory decisions, wording the Memory, then the reply"
    );

    Ok(())
}

#[laravel::test]
async fn answering_a_question_records_every_look_up(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.95)
            .decides("nothing", 0.9)
            .replies(calls("weigh_ins", json!({})))
            .replies(says("You haven't weighed in this week."))
            .spends(Usage::tokens(500, 40)),
    );
    let member = onboarded_member().await?;

    let models = models_spent_on(&app, &member, "how much did I weigh this week?").await?;

    assert_eq!(
        models,
        [JEV, JEV, SONNET, SONNET],
        "the decisions, the look-up, then the answer"
    );

    Ok(())
}

#[laravel::test]
async fn reading_a_workout_records_its_tokens(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("workout", 0.95)
            .decides("nothing", 0.9)
            .replies(calls(
                "log_workout",
                json!({ "exercises": [{ "name": "Push-up", "sets": [{ "weight_kg": null, "reps": 20 }] }] }),
            ))
            .spends(Usage::tokens(500, 40)),
    );
    let member = onboarded_member().await?;

    let models = models_spent_on(&app, &member, "did twenty push ups before work").await?;

    assert_eq!(models, [JEV, JEV, SONNET], "the decisions, then reading the sets");

    Ok(())
}

#[laravel::test]
async fn scheduling_a_check_in_records_its_tokens(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("check_in", 0.95)
            .decides("nothing", 0.9)
            .replies(says("When should I remind you?"))
            .spends(Usage::tokens(500, 40)),
    );
    let member = onboarded_member().await?;

    let models = models_spent_on(&app, &member, "remind me about creatine").await?;

    assert_eq!(models, [JEV, JEV, SONNET], "the decisions, then reading the reminder");

    Ok(())
}

#[laravel::test]
async fn the_estimate_prices_this_months_calls_on_the_current_provider(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;

    // Last month, in Ho Chi Minh City: left out.
    app.travel_to("2026-11-30T16:00:00Z".parse::<Timestamp>()?);
    let old = message_of(&member, "old").await?;
    seed(&member, &old, Provider::OpenRouter, SONNET, Usage::tokens(1_000_000, 0)).await?;

    // 1 December, 00:30 in Ho Chi Minh City: counted.
    app.travel_to("2026-11-30T17:30:00Z".parse::<Timestamp>()?);
    let first = message_of(&member, "first").await?;
    seed(
        &member,
        &first,
        Provider::OpenRouter,
        SONNET,
        Usage::tokens(10_000, 2_000),
    )
    .await?;
    seed(
        &member,
        &first,
        Provider::OpenRouter,
        JEV,
        Usage {
            input_tokens: 120,
            output_tokens: 0,
            cost: Some(0.0001),
        },
    )
    .await?;

    app.travel_to("2026-12-10T05:00:00Z".parse::<Timestamp>()?);
    let second = message_of(&member, "second").await?;
    seed(
        &member,
        &second,
        Provider::OpenRouter,
        GEMINI,
        Usage::tokens(20_000, 1_000),
    )
    .await?;
    // Before the switch to OpenRouter, and another Member's: left out.
    seed(
        &member,
        &second,
        Provider::DeepSeek,
        "deepseek-flash",
        Usage::tokens(50_000, 5_000),
    )
    .await?;
    let theirs = message_of(&someone_else, "theirs").await?;
    seed(
        &someone_else,
        &theirs,
        Provider::OpenRouter,
        SONNET,
        Usage::tokens(10_000, 2_000),
    )
    .await?;

    let catalogue = FakeAi::catalogue_for(Provider::OpenRouter);
    let month = MonthOfUsage::of(member.id, "Asia/Ho_Chi_Minh", Provider::OpenRouter, &catalogue).await?;

    // Sonnet $3/$15 per 1M: 0.03 + 0.03. Jev reported $0.0001. Gemini $0.30/$2.50: 0.006 + 0.0025.
    let expected = 0.06 + 0.0001 + 0.0085;
    assert_eq!(month.month, "December");
    assert!(close(month.cost, expected), "{}", month.cost);
    assert!(close(month.cost_per_day, expected / 10.0), "{}", month.cost_per_day);
    assert_eq!(month.tokens, 12_000 + 120 + 21_000);
    assert_eq!(month.tokens_per_day, 3_312);
    assert_eq!(month.lines[0].purpose, Purpose::Message);
    assert_eq!(month.lines[0].count, 2);
    assert!(!month.partly_priced);

    app.get("/settings/ai")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/AiProviders")
        .equals("usage.month", "December")
        .equals("usage.provider", "open_router")
        .equals("usage.lines.0.purpose", "message")
        .equals("usage.lines.0.count", 2)
        .equals("usage.partly_priced", false);

    Ok(())
}

#[laravel::test]
async fn calls_on_a_model_without_a_price_mark_the_estimate_partial(_app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let message = message_of(&member, "hi").await?;
    seed(&member, &message, Provider::OpenRouter, JEV, Usage::tokens(120, 0)).await?;

    let catalogue = FakeAi::catalogue_for(Provider::OpenRouter);
    let month = MonthOfUsage::of(member.id, "Asia/Ho_Chi_Minh", Provider::OpenRouter, &catalogue).await?;

    assert_eq!(month.cost, 0.0);
    assert_eq!(month.tokens, 120);
    assert!(month.partly_priced);

    Ok(())
}

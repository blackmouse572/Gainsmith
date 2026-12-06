//! A Rig agent's tool loop through the app's AI client: scripted by FakeAi, and on the live client against
//! recorded-shape responses. No real network.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use app::ai::{
    AgentError, AgentLoop, AiClient, Credentials, FakeAi, Generated, Message, Provider, ProviderClient, Role, Source,
    ToolCall, Usage,
};
use laravel::http::client;
use laravel::testing::prelude::*;
use rig_agent::tool::{Tool, ToolContext};
use serde::Deserialize;
use serde_json::Value;

const MAIN_MODEL: &str = "anthropic/claude-sonnet-4.5";

fn open_router() -> Credentials {
    Credentials::new(Provider::OpenRouter, "sk-or-v1-test")
}

/// Looks up a Weigh-in, and keeps every day it was asked about, as a tool collects what it did for the reply.
#[derive(Clone, Default)]
struct WeighInNear {
    asked: Arc<Mutex<Vec<String>>>,
}

#[derive(Deserialize)]
struct Day {
    day: String,
}

impl Tool for WeighInNear {
    const NAME: &'static str = "weigh_in_near";
    type Args = Day;
    type Output = Value;
    type Error = Infallible;

    fn description(&self) -> String {
        "The Weigh-in closest to a day.".into()
    }

    fn parameters(&self) -> Value {
        json!({ "type": "object", "properties": { "day": { "type": "string" } }, "required": ["day"] })
    }

    async fn call(&self, _context: &mut ToolContext, args: Day) -> Result<Value, Infallible> {
        self.asked.lock().unwrap().push(args.day);
        Ok(json!({ "kg": 57.2 }))
    }
}

fn calls_weigh_in_near() -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "weigh_in_near".into(),
            arguments: json!({ "day": "2026-11-03" }),
        }],
        ..Generated::default()
    }
}

#[laravel::test]
async fn a_tool_call_runs_the_tool_and_its_result_goes_back_to_the_model(_app: Application) -> laravel::Result<()> {
    let ai = Arc::new(
        FakeAi::new()
            .spends(Usage::tokens(900, 40))
            .replies(calls_weigh_in_near())
            .replies(Generated {
                text: "You weighed 57.2 kg a month ago.".into(),
                ..Generated::default()
            }),
    );
    let tool = WeighInNear::default();

    let ran = AgentLoop::new(Arc::clone(&ai) as Arc<dyn AiClient>, open_router(), MAIN_MODEL)
        .system("Answer from the tools.")
        .tool(tool.clone())
        .run(
            &[
                Message::user("hi"),
                Message::assistant("Hi! How can I help?"),
                Message::user("what did I weigh a month ago?"),
            ],
            4,
        )
        .await;

    assert_eq!(ran.reply?, "You weighed 57.2 kg a month ago.");
    assert_eq!(*tool.asked.lock().unwrap(), ["2026-11-03"]);
    assert_eq!(
        ran.usages,
        [Usage::tokens(900, 40); 2],
        "each model call reports its usage"
    );

    let generations = ai.generations();
    assert_eq!(generations.len(), 2);
    let first = &generations[0];
    assert_eq!(first.system, "Answer from the tools.");
    assert_eq!(first.tools[0].name, "weigh_in_near");
    assert_eq!(
        first.messages.len(),
        3,
        "the conversation so far, then the message to answer"
    );
    assert_eq!(first.messages[1].text, "Hi! How can I help?");
    assert!(!first.web_search);

    let second = &generations[1].messages;
    assert_eq!(second.len(), 5);
    assert_eq!(second[3].role, Role::Assistant);
    assert_eq!(second[3].tool_calls, calls_weigh_in_near().tool_calls);
    assert_eq!(second[4].role, Role::Tool);
    assert_eq!(second[4].tool_call_id.as_deref(), Some("call_1"));
    assert_eq!(serde_json::from_str::<Value>(&second[4].text)?, json!({ "kg": 57.2 }));

    Ok(())
}

#[laravel::test]
async fn web_search_reaches_every_call_and_its_sources_come_back(_app: Application) -> laravel::Result<()> {
    let protein = Source {
        url: "https://example.org/protein".into(),
        title: "Protein meta-analysis".into(),
    };
    let ai = Arc::new(FakeAi::new().replies(Generated {
        text: "About 1.6 g of protein per kg.".into(),
        sources: vec![protein.clone()],
        ..Generated::default()
    }));

    let ran = AgentLoop::new(Arc::clone(&ai) as Arc<dyn AiClient>, open_router(), MAIN_MODEL)
        .web_search()
        .run(&[Message::user("how much protein to build muscle?")], 2)
        .await;

    assert_eq!(ran.reply?, "About 1.6 g of protein per kg.");
    assert_eq!(ran.sources, [protein]);
    assert!(ai.generations()[0].web_search);

    Ok(())
}

#[laravel::test]
async fn a_failed_call_keeps_its_ai_error(_app: Application) -> laravel::Result<()> {
    let ai = Arc::new(
        FakeAi::new()
            .out_of_credit("sk-or-v1-test")
            .replies(calls_weigh_in_near()),
    );

    let ran = AgentLoop::new(Arc::clone(&ai) as Arc<dyn AiClient>, open_router(), MAIN_MODEL)
        .tool(WeighInNear::default())
        .run(&[Message::user("what did I weigh a month ago?")], 4)
        .await;

    let Err(AgentError::Ai(error)) = ran.reply else {
        panic!("expected the provider's error, got {:?}", ran.reply);
    };
    assert!(error.needs_new_key());

    Ok(())
}

#[laravel::test]
async fn a_model_that_never_stops_calling_tools_runs_out_of_turns(_app: Application) -> laravel::Result<()> {
    let ai = Arc::new(
        FakeAi::new()
            .spends(Usage::tokens(10, 5))
            .replies(calls_weigh_in_near())
            .replies(calls_weigh_in_near()),
    );

    let ran = AgentLoop::new(Arc::clone(&ai) as Arc<dyn AiClient>, open_router(), MAIN_MODEL)
        .tool(WeighInNear::default())
        .run(&[Message::user("what did I weigh a month ago?")], 2)
        .await;

    assert!(matches!(ran.reply, Err(AgentError::MaxTurns(2))), "{:?}", ran.reply);
    assert_eq!(ran.usages.len(), 2, "the calls made still cost the Member");

    Ok(())
}

#[laravel::test]
async fn the_live_client_runs_the_tool_loop_over_open_router(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "openrouter.ai/api/v1/chat/completions",
            client::sequence()
                .push(json!({
                    "choices": [{ "message": {
                        "content": null,
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "weigh_in_near", "arguments": "{\"day\": \"2026-11-03\"}" },
                        }],
                    }, "finish_reason": "tool_calls" }],
                    "usage": { "prompt_tokens": 900, "completion_tokens": 40, "cost": 0.0033 },
                }))
                .push(json!({
                    "choices": [{ "message": { "content": "You weighed 57.2 kg." }, "finish_reason": "stop" }],
                    "usage": { "prompt_tokens": 950, "completion_tokens": 12, "cost": 0.0031 },
                })),
        )
        .prevent_stray_requests();

    let ran = AgentLoop::new(Arc::new(ProviderClient), open_router(), MAIN_MODEL)
        .system("Answer from the tools.")
        .tool(WeighInNear::default())
        .run(&[Message::user("what did I weigh a month ago?")], 4)
        .await;

    assert_eq!(ran.reply?, "You weighed 57.2 kg.");
    assert_eq!(ran.usages.len(), 2);
    assert_eq!(ran.usages[1].cost, Some(0.0031));
    http.assert_sent(|request| {
        let messages = &request.data()["messages"];
        messages[2]["tool_calls"][0]["id"] == "call_1"
            && messages[3]["role"] == "tool"
            && messages[3]["tool_call_id"] == "call_1"
            && messages[3]["content"] == "{\"kg\":57.2}"
    });

    Ok(())
}

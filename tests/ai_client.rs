//! The live OpenRouter and DeepSeek client, against recorded-shape responses. No real network.

use app::ai::{
    AiClient, AiError, Chunk, Credentials, Decision, Generation, Image, JEV, Message, Provider, ProviderClient, Tool,
    ToolCall, Usage,
};
use laravel::http::client;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

fn open_router() -> Credentials {
    Credentials::new(Provider::OpenRouter, "sk-or-v1-test")
}

fn deep_seek() -> Credentials {
    Credentials::new(Provider::DeepSeek, "sk-test")
}

#[laravel::test]
async fn the_open_router_catalogue_has_prices_and_capabilities(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "openrouter.ai/api/v1/models",
            json!({ "data": [
                {
                    "id": "anthropic/claude-sonnet-4.5",
                    "name": "Anthropic: Claude Sonnet 4.5",
                    "pricing": { "prompt": "0.000003", "completion": "0.000015" },
                    "architecture": { "input_modalities": ["text", "image"] },
                    "supported_parameters": ["tools", "temperature"],
                },
                {
                    "id": "deepseek/deepseek-v3.2",
                    "name": "DeepSeek: V3.2",
                    "pricing": { "prompt": "0.00000028", "completion": "0.00000042" },
                    "architecture": { "input_modalities": ["text"] },
                    "supported_parameters": ["tools"],
                },
            ]}),
        )
        .prevent_stray_requests();

    let models = ProviderClient.catalogue(&open_router()).await?;

    assert_eq!(models[0].id, JEV, "Jev is always offered as the decision model");
    assert!(models[0].decides_only && !models[0].can_be_main());
    let sonnet = &models[1];
    assert_eq!((sonnet.input_price, sonnet.output_price), (Some(3.0), Some(15.0)));
    assert!(sonnet.can_be_main());
    assert!(!models[2].can_be_main(), "a text-only model can't be the main model");
    http.assert_sent(|request| request.has_header("authorization", "Bearer sk-or-v1-test"));

    Ok(())
}

#[laravel::test]
async fn deep_seek_models_get_their_documented_capabilities(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.deepseek.com/models",
        json!({ "data": [{ "id": "deepseek-flash" }, { "id": "deepseek-chat" }] }),
    );

    let models = ProviderClient.catalogue(&deep_seek()).await?;

    assert_eq!(models[0].name, "DeepSeek Flash");
    assert!(models[0].can_be_main());
    assert!(!models[1].can_be_main());

    Ok(())
}

#[laravel::test]
async fn a_rejected_key_names_the_provider_and_status(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "openrouter.ai/api/v1/key",
            client::response().status(401).json(json!({ "error": { "code": 401 } })),
        )
        .with("api.deepseek.com/user/balance", json!({ "is_available": true }));

    let error = ProviderClient
        .check(&open_router())
        .await
        .expect_err("the key is rejected");
    assert!(matches!(error, AiError::Rejected { status: 401, .. }));
    assert_eq!(
        error.to_string(),
        "OpenRouter rejected this key (401). It may be cut short: copy the whole key and paste it again."
    );
    ProviderClient.check(&deep_seek()).await?;

    Ok(())
}

#[laravel::test]
async fn provider_errors_keep_their_message(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "openrouter.ai/api/v1/key",
        client::response()
            .status(429)
            .json(json!({ "error": { "message": "Rate limit exceeded" } })),
    );

    let error = ProviderClient.check(&open_router()).await.expect_err("rate limited");
    assert_eq!(
        error.to_string(),
        "OpenRouter returned an error (429): Rate limit exceeded"
    );
    assert!(!error.needs_new_key());

    Ok(())
}

#[laravel::test]
async fn an_empty_account_needs_the_member(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.deepseek.com/chat/completions",
        client::response()
            .status(402)
            .json(json!({ "error": { "message": "Insufficient Balance" } })),
    );
    let generation = Generation {
        system: "Be brief.".into(),
        messages: vec![Message::user("hi")],
        tools: vec![],
        ..Generation::default()
    };

    let error = ProviderClient
        .generate(&deep_seek(), "deepseek-flash", &generation)
        .await
        .expect_err("out of credit");
    assert!(matches!(
        error,
        AiError::OutOfCredit {
            provider: Provider::DeepSeek
        }
    ));
    assert!(error.needs_new_key());

    Ok(())
}

#[laravel::test]
async fn jev_decides_with_probabilities(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "openrouter.ai/api/alpha/decisions",
        json!({
            "id": "dec_1",
            "model": JEV,
            "answers": { "answer": {
                "type": "choice",
                "choice": "weigh_in",
                "probabilities": { "weigh_in": 0.93, "meal": 0.05, "workout": 0.02 },
                "confidence": 0.93,
            }},
            "usage": { "input_tokens": 120, "output_tokens": 0, "cost": 0.0001 },
        }),
    );
    let decision = Decision::new("What is this message?")
        .context("Member: 62.3")
        .option("weigh_in", "A body weight in kg")
        .option("meal", "Something they ate")
        .option("workout", "Sets they did");

    let decided = ProviderClient
        .decide(&open_router(), JEV, &decision)
        .await?
        .expect("an answer");

    assert_eq!(decided.choice, "weigh_in");
    assert_eq!(decided.confidence(), 0.93);
    assert_eq!(
        decided.usage,
        Usage {
            input_tokens: 120,
            output_tokens: 0,
            cost: Some(0.0001)
        }
    );
    http.assert_sent(|request| {
        let body = request.data();
        body["model"] == JEV
            && body["questions"]["answer"]["type"] == "choice"
            && body["questions"]["answer"]["criteria"]["meal"] == "Something they ate"
    });

    Ok(())
}

#[laravel::test]
async fn a_photo_jev_cannot_read_gets_a_plain_message(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "openrouter.ai/api/alpha/decisions",
        client::response().status(400).json(json!({
            "detail": { "error_type": "api_usage_error", "message": "Invalid image dimensions." }
        })),
    );
    let decision = Decision::new("What is this photo about?")
        .option("meal", "Something they ate")
        .image(Image {
            media_type: "image/jpeg".into(),
            base64: "AAAA".into(),
        });

    let error = ProviderClient
        .decide(&open_router(), JEV, &decision)
        .await
        .expect_err("a photo Jev refused");

    assert!(matches!(&error, AiError::Photo { message, .. } if message == "Invalid image dimensions."));
    assert_eq!(
        error.to_string(),
        "OpenRouter couldn't read this photo. Try another photo, or tell me in a few words."
    );
    assert!(!error.needs_new_key());

    Ok(())
}

#[laravel::test]
async fn a_refusal_is_no_answer(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "openrouter.ai/api/alpha/decisions",
        json!({ "model": JEV, "answers": { "answer": { "type": "refusal" } }, "usage": {} }),
    );

    let decided = ProviderClient
        .decide(
            &open_router(),
            JEV,
            &Decision::new("?").option("a", "A").option("b", "B"),
        )
        .await?;
    assert_eq!(decided, None);

    Ok(())
}

#[laravel::test]
async fn chat_models_decide_with_their_own_confidence(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.deepseek.com/chat/completions",
        json!({ "choices": [{ "message": { "content": "{\"choice\": \"meal\", \"confidence\": 0.8}" } }] }),
    );
    let decision = Decision::new("What is this message?")
        .option("weigh_in", "A body weight")
        .option("meal", "Something they ate")
        .option("workout", "Sets they did");

    let decided = ProviderClient
        .decide(&deep_seek(), "deepseek-flash", &decision)
        .await?
        .expect("an answer");

    assert_eq!(decided.choice, "meal");
    assert!((decided.probabilities["weigh_in"] - 0.1).abs() < 1e-9);

    Ok(())
}

#[laravel::test]
async fn generation_sends_photos_and_reads_tool_calls(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "openrouter.ai/api/v1/chat/completions",
        json!({
            "choices": [{ "message": {
                "content": "Logged it.",
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": "log_meal", "arguments": "{\"calories\": 650}" },
                }],
            }}],
            "usage": { "prompt_tokens": 900, "completion_tokens": 40 },
        }),
    );
    let photo = Image {
        media_type: "image/jpeg".into(),
        base64: "AAAA".into(),
    };
    let generation = Generation {
        system: "You log meals.".into(),
        messages: vec![Message::user("lunch").image(photo)],
        tools: vec![Tool {
            name: "log_meal".into(),
            description: "Log a Meal".into(),
            parameters: json!({ "type": "object" }),
        }],
        ..Generation::default()
    };

    let generated = ProviderClient
        .generate(&open_router(), "anthropic/claude-sonnet-4.5", &generation)
        .await?;

    assert_eq!(generated.text, "Logged it.");
    assert_eq!(generated.tool_calls[0].name, "log_meal");
    assert_eq!(generated.tool_calls[0].arguments, json!({ "calories": 650 }));
    assert_eq!((generated.usage.input_tokens, generated.usage.output_tokens), (900, 40));
    http.assert_sent(|request| {
        let body = request.data();
        body["messages"][1]["content"][1]["image_url"]["url"] == "data:image/jpeg;base64,AAAA"
            && body["tools"][0]["function"]["name"] == "log_meal"
    });

    Ok(())
}

#[laravel::test]
async fn tool_results_go_back_to_the_model_with_their_call(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "openrouter.ai/api/v1/chat/completions",
        json!({ "choices": [{ "message": { "content": "You weighed 57.2 kg." } }] }),
    );
    let call = ToolCall {
        id: "call_1".into(),
        name: "weigh_in_near".into(),
        arguments: json!({ "day": "2026-11-03" }),
    };
    let generation = Generation {
        system: "Answer from the tools.".into(),
        messages: vec![
            Message::user("what did I weigh a month ago?"),
            Message::calling("", vec![call.clone()]),
            Message::tool_result(&call, &json!({ "kg": 57.2 })),
        ],
        tools: vec![Tool {
            name: "weigh_in_near".into(),
            description: "The Weigh-in closest to a day.".into(),
            parameters: json!({ "type": "object", "properties": { "day": { "type": "string" } } }),
        }],
        ..Generation::default()
    };

    ProviderClient
        .generate(&open_router(), "anthropic/claude-sonnet-4.5", &generation)
        .await?;

    http.assert_sent(|request| {
        let messages = &request.data()["messages"];
        messages[2]["tool_calls"][0]["id"] == "call_1"
            && messages[2]["tool_calls"][0]["function"]["arguments"] == "{\"day\":\"2026-11-03\"}"
            && messages[3]["role"] == "tool"
            && messages[3]["tool_call_id"] == "call_1"
            && messages[3]["content"] == "{\"kg\":57.2}"
    });

    Ok(())
}

#[laravel::test]
async fn open_router_searches_the_web_and_returns_its_sources(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "openrouter.ai/api/v1/chat/completions",
        json!({ "choices": [{ "message": {
            "content": "About 1.6 g of protein per kg.",
            "annotations": [
                { "type": "url_citation", "url_citation": { "url": "https://example.org/protein", "title": "Protein meta-analysis" } },
                { "type": "url_citation", "url_citation": { "url": "https://example.org/protein", "title": "Protein meta-analysis" } },
            ],
        }}] }),
    );
    let generation = Generation {
        system: "Advise.".into(),
        messages: vec![Message::user("how much protein to build muscle?")],
        web_search: true,
        ..Generation::default()
    };

    let generated = ProviderClient
        .generate(&open_router(), "anthropic/claude-sonnet-4.5", &generation)
        .await?;

    assert_eq!(generated.sources.len(), 1);
    assert_eq!(generated.sources[0].url, "https://example.org/protein");
    assert_eq!(generated.sources[0].title, "Protein meta-analysis");
    http.assert_sent(|request| request.data()["tools"][0]["type"] == "openrouter:web_search");

    Ok(())
}

#[laravel::test]
async fn deep_seek_gets_no_web_search_tool(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "api.deepseek.com/chat/completions",
        json!({ "choices": [{ "message": { "content": "Hi." } }] }),
    );
    let generation = Generation {
        system: "Advise.".into(),
        messages: vec![Message::user("hello")],
        web_search: true,
        ..Generation::default()
    };

    ProviderClient
        .generate(&deep_seek(), "deepseek-chat", &generation)
        .await?;

    http.assert_sent(|request| request.data()["tools"].is_null());

    Ok(())
}

#[laravel::test]
async fn replies_stream_as_they_are_written(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "openrouter.ai/api/v1/chat/completions",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"Nice \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"lift!\"},\"finish_reason\":\"stop\"}]}\n\n",
                "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":42,\"completion_tokens\":3,\"cost\":0.00017}}\n\n",
                "data: [DONE]\n\n",
            )),
    );
    let generation = Generation {
        system: "Be brief.".into(),
        messages: vec![Message::user("bench 80x8")],
        tools: vec![],
        ..Generation::default()
    };

    let chunks: Vec<Chunk> = ProviderClient
        .stream(&open_router(), "anthropic/claude-sonnet-4.5", &generation)
        .await?
        .try_collect()
        .await?;

    assert_eq!(
        chunks,
        [
            Chunk::Text("Nice ".into()),
            Chunk::Text("lift!".into()),
            Chunk::Usage(Usage {
                input_tokens: 42,
                output_tokens: 3,
                cost: Some(0.00017)
            }),
        ]
    );
    http.assert_sent(|request| request.data()["stream"] == true);

    Ok(())
}

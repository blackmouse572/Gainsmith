//! OpenRouter and DeepSeek. Both speak OpenAI's chat completions format; OpenRouter also runs Jev
//! through its Decisions API.

use std::collections::BTreeMap;

use async_trait::async_trait;
use laravel::container::singleton;
use laravel::http::client::{self, PendingRequest, Response};
use laravel::stream::{StreamExt, TryStreamExt, try_stream};
use serde_json::{Value, json};

use super::{
    AiClient, AiError, CatalogueModel, Chunk, Credentials, Decided, Decision, Generated, Generation, Image, JEV,
    Provider, Role, Source, TextStream, ToolCall, Usage,
};

/// The live client, for whichever provider the Member's credentials name.
pub struct ProviderClient;

#[singleton(as = dyn AiClient)]
async fn provider_client() -> laravel::Result<ProviderClient> {
    Ok(ProviderClient)
}

impl Provider {
    fn api(self) -> &'static str {
        match self {
            Provider::OpenRouter => "https://openrouter.ai/api/v1",
            Provider::DeepSeek => "https://api.deepseek.com",
        }
    }
}

fn api(credentials: &Credentials) -> PendingRequest {
    client::base_url(credentials.provider.api())
        .token(&credentials.key)
        .accept_json()
}

/// Sends a request and turns failures into errors a Member can act on.
async fn send(
    provider: Provider,
    request: impl IntoFuture<Output = Result<Response, client::Error>>,
) -> Result<Response, AiError> {
    let response = request.await.map_err(|_| AiError::Unreachable { provider })?;
    if response.successful() {
        return Ok(response);
    }

    Err(failure(provider, &response))
}

fn failure(provider: Provider, response: &Response) -> AiError {
    let status = response.status().as_u16();
    if status == 401 || status == 403 {
        return AiError::Rejected { provider, status };
    }
    if status == 402 {
        return AiError::OutOfCredit { provider };
    }

    let body: Value = response.json().unwrap_or_default();
    let message = body["error"]["message"]
        .as_str()
        .or_else(|| body["detail"]["message"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| response.text().into_owned());
    if matches!(status, 400 | 413 | 422) && message.to_ascii_lowercase().contains("image") {
        return AiError::Photo { provider, message };
    }

    AiError::Provider {
        provider,
        status,
        message,
    }
}

fn json_of(provider: Provider, response: &Response) -> Result<Value, AiError> {
    response.json().map_err(|_| AiError::Malformed { provider })
}

#[async_trait]
impl AiClient for ProviderClient {
    async fn check(&self, credentials: &Credentials) -> Result<(), AiError> {
        let path = match credentials.provider {
            Provider::OpenRouter => "/key",
            Provider::DeepSeek => "/user/balance",
        };
        send(credentials.provider, api(credentials).get(path)).await?;

        Ok(())
    }

    async fn catalogue(&self, credentials: &Credentials) -> Result<Vec<CatalogueModel>, AiError> {
        let provider = credentials.provider;
        let body = json_of(provider, &send(provider, api(credentials).get("/models")).await?)?;
        let entries = body["data"].as_array().cloned().unwrap_or_default();

        Ok(match provider {
            Provider::OpenRouter => open_router_catalogue(&entries),
            Provider::DeepSeek => entries
                .iter()
                .filter_map(|entry| entry["id"].as_str())
                .map(deep_seek_model)
                .collect(),
        })
    }

    async fn decide(
        &self,
        credentials: &Credentials,
        model: &str,
        decision: &Decision,
    ) -> Result<Option<Decided>, AiError> {
        if credentials.provider == Provider::OpenRouter && is_jev(model) {
            return decide_with_jev(credentials, model, decision).await;
        }

        decide_with_chat(credentials, model, decision).await
    }

    async fn generate(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<Generated, AiError> {
        let provider = credentials.provider;
        let request = api(credentials)
            .post("/chat/completions")
            .json(chat_body(provider, model, generation, false));
        let body = json_of(provider, &send(provider, request).await?)?;

        read_completion(provider, &body)
    }

    async fn stream(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<TextStream, AiError> {
        let provider = credentials.provider;
        let response = api(credentials)
            .post("/chat/completions")
            .json(chat_body(provider, model, generation, true))
            .stream()
            .await
            .map_err(|_| AiError::Unreachable { provider })?;

        if !response.successful() {
            let response = response
                .into_response()
                .await
                .map_err(|_| AiError::Unreachable { provider })?;
            return Err(failure(provider, &response));
        }

        let mut events = response.events();
        let text = try_stream! {
            while let Some(event) = events.try_next().await.map_err(|_| AiError::Unreachable { provider })? {
                if event.data() == "[DONE]" {
                    break;
                }
                let chunk: Value = event.json().map_err(|_| AiError::Malformed { provider })?;
                if let Some(text) = chunk["choices"][0]["delta"]["content"].as_str().filter(|text| !text.is_empty()) {
                    yield Chunk::Text(text.to_owned());
                }
                let usage = usage_of(&chunk["usage"]);
                if !usage.is_empty() {
                    yield Chunk::Usage(usage);
                }
            }
        };

        Ok(text.boxed())
    }
}

fn is_jev(model: &str) -> bool {
    model.trim_start_matches('~').starts_with("typesafe/jev")
}

fn open_router_catalogue(entries: &[Value]) -> Vec<CatalogueModel> {
    let mut models: Vec<CatalogueModel> = entries.iter().filter_map(open_router_model).collect();
    if !models.iter().any(|model| model.id == JEV) {
        models.insert(0, CatalogueModel::jev());
    }

    models
}

fn open_router_model(entry: &Value) -> Option<CatalogueModel> {
    let id = entry["id"].as_str()?;
    let mut model = CatalogueModel::new(id, entry["name"].as_str().unwrap_or(id));

    let per_million = |price: &Value| {
        price
            .as_str()
            .and_then(|price| price.parse::<f64>().ok())
            .map(|price| price * 1e6)
    };
    model.input_price = per_million(&entry["pricing"]["prompt"]);
    model.output_price = per_million(&entry["pricing"]["completion"]);

    let listed = |list: &Value, item: &str| {
        list.as_array()
            .is_some_and(|list| list.iter().any(|value| value == item))
    };
    model.sees_photos = listed(&entry["architecture"]["input_modalities"], "image");
    model.uses_tools = listed(&entry["supported_parameters"], "tools");
    model.decides_only = is_jev(id);

    Some(model)
}

/// DeepSeek's model list carries ids only, so what each model can do comes from DeepSeek's docs.
fn deep_seek_model(id: &str) -> CatalogueModel {
    let name = id
        .split('-')
        .map(|word| match word {
            "deepseek" => "DeepSeek".to_owned(),
            word => word[..1].to_uppercase() + &word[1..],
        })
        .collect::<Vec<_>>()
        .join(" ");
    let model = CatalogueModel::new(id, &name);

    // Peak-hour prices from api-docs.deepseek.com/quick_start/pricing, so the usage estimate errs high.
    match id {
        "deepseek-flash" => model.priced(0.3, 1.2).sees_photos().uses_tools(),
        "deepseek-chat" => model.priced(0.28, 0.42).uses_tools(),
        _ => model,
    }
}

async fn decide_with_jev(
    credentials: &Credentials,
    model: &str,
    decision: &Decision,
) -> Result<Option<Decided>, AiError> {
    let provider = credentials.provider;
    let mut state = vec![json!(decision.context)];
    state.extend(decision.images.iter().map(image_part));
    let criteria: serde_json::Map<String, Value> = decision
        .options
        .iter()
        .map(|option| (option.key.clone(), json!(option.description)))
        .collect();

    let request = client::post("https://openrouter.ai/api/alpha/decisions")
        .token(&credentials.key)
        .json(json!({
            "model": model,
            "state": state,
            "questions": {
                "answer": { "type": "choice", "instructions": decision.question, "criteria": criteria },
            },
        }));
    let body = json_of(provider, &send(provider, request).await?)?;
    let answer = &body["answers"]["answer"];
    if answer["type"] != "choice" {
        return Ok(None);
    }

    let choice = answer["choice"]
        .as_str()
        .ok_or(AiError::Malformed { provider })?
        .to_owned();
    let probabilities = answer["probabilities"]
        .as_object()
        .ok_or(AiError::Malformed { provider })?
        .iter()
        .filter_map(|(key, probability)| Some((key.clone(), probability.as_f64()?)))
        .collect();

    Ok(Some(Decided {
        choice,
        probabilities,
        usage: usage_of(&body["usage"]),
    }))
}

/// Chat models have no probabilities of their own, so they report a confidence for their pick.
async fn decide_with_chat(
    credentials: &Credentials,
    model: &str,
    decision: &Decision,
) -> Result<Option<Decided>, AiError> {
    let provider = credentials.provider;
    let options: String = decision
        .options
        .iter()
        .map(|option| format!("- {}: {}\n", option.key, option.description))
        .collect();
    let mut prompt = super::Message::user(&format!(
        "{}\n\nQuestion: {}\n\nOptions:\n{options}",
        decision.context, decision.question
    ));
    prompt.images = decision.images.clone();

    let generation = Generation {
        system:
            "Pick exactly one option. Reply only with JSON: {\"choice\": \"<option key>\", \"confidence\": <0 to 1>}. \
                 Use a low confidence when you are unsure."
                .to_owned(),
        messages: vec![prompt],
        ..Generation::default()
    };
    let mut body = chat_body(provider, model, &generation, false);
    body["response_format"] = json!({ "type": "json_object" });

    let reply = json_of(
        provider,
        &send(provider, api(credentials).post("/chat/completions").json(body)).await?,
    )?;
    let Generated { text, usage, .. } = read_completion(provider, &reply)?;
    let Ok(picked) = serde_json::from_str::<Value>(&text) else {
        return Ok(None);
    };
    let Some(choice) = picked["choice"]
        .as_str()
        .filter(|choice| decision.options.iter().any(|option| option.key == *choice))
    else {
        return Ok(None);
    };

    let confidence = picked["confidence"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0);
    let others = (1.0 - confidence) / (decision.options.len().saturating_sub(1).max(1)) as f64;
    let probabilities = decision
        .options
        .iter()
        .map(|option| {
            (
                option.key.clone(),
                if option.key == choice { confidence } else { others },
            )
        })
        .collect::<BTreeMap<_, _>>();

    Ok(Some(Decided {
        choice: choice.to_owned(),
        probabilities,
        usage,
    }))
}

fn image_part(image: &Image) -> Value {
    json!({ "type": "image_url", "image_url": { "url": image.data_url() } })
}

fn chat_body(provider: Provider, model: &str, generation: &Generation, stream: bool) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": generation.system })];
    messages.extend(generation.messages.iter().map(chat_message));

    let mut body = json!({ "model": model, "messages": messages, "stream": stream });
    if stream {
        body["stream_options"] = json!({ "include_usage": true });
    }
    let mut tools: Vec<Value> = generation
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": { "name": tool.name, "description": tool.description, "parameters": tool.parameters },
            })
        })
        .collect();
    if generation.web_search && provider == Provider::OpenRouter {
        tools.push(json!({ "type": "openrouter:web_search", "parameters": { "max_results": WEB_RESULTS } }));
    }
    if !tools.is_empty() {
        body["tools"] = json!(tools);
    }

    body
}

/// Pages one web search reads. OpenRouter bills each result, so a few keep the Member's cost low.
const WEB_RESULTS: u64 = 5;

/// The pages OpenRouter's web search cited, once each, as `url_citation` annotations on the message.
fn sources_of(message: &Value) -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for citation in message["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|annotation| annotation["type"] == "url_citation")
        .map(|annotation| &annotation["url_citation"])
    {
        let Some(url) = citation["url"].as_str().filter(|url| url.starts_with("http")) else {
            continue;
        };
        if sources.iter().any(|source| source.url == url) {
            continue;
        }
        sources.push(Source {
            url: url.to_owned(),
            title: citation["title"].as_str().unwrap_or(url).trim().to_owned(),
        });
    }

    sources
}

fn chat_message(message: &super::Message) -> Value {
    let content = if message.images.is_empty() {
        json!(message.text)
    } else {
        let mut parts = vec![json!({ "type": "text", "text": message.text })];
        parts.extend(message.images.iter().map(image_part));
        json!(parts)
    };

    match message.role {
        Role::User => json!({ "role": "user", "content": content }),
        Role::Assistant if message.tool_calls.is_empty() => json!({ "role": "assistant", "content": content }),
        Role::Assistant => json!({
            "role": "assistant",
            "content": content,
            "tool_calls": message.tool_calls.iter().map(|call| json!({
                "id": call.id,
                "type": "function",
                "function": { "name": call.name, "arguments": call.arguments.to_string() },
            })).collect::<Vec<_>>(),
        }),
        Role::Tool => json!({ "role": "tool", "tool_call_id": message.tool_call_id, "content": content }),
    }
}

fn read_completion(provider: Provider, body: &Value) -> Result<Generated, AiError> {
    let message = &body["choices"][0]["message"];
    if message.is_null() {
        return Err(AiError::Malformed { provider });
    }

    let tool_calls = message["tool_calls"]
        .as_array()
        .map(|calls| {
            calls
                .iter()
                .map(|call| ToolCall {
                    id: call["id"].as_str().unwrap_or_default().to_owned(),
                    name: call["function"]["name"].as_str().unwrap_or_default().to_owned(),
                    arguments: call["function"]["arguments"]
                        .as_str()
                        .and_then(|arguments| serde_json::from_str(arguments).ok())
                        .unwrap_or(Value::Null),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(Generated {
        text: message["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls,
        usage: usage_of(&body["usage"]),
        sources: sources_of(message),
    })
}

/// Chat completions name tokens prompt and completion; Jev names them input and output. OpenRouter adds the cost.
fn usage_of(usage: &Value) -> Usage {
    let tokens = |names: [&str; 2]| names.iter().find_map(|name| usage[*name].as_u64()).unwrap_or_default();

    Usage {
        input_tokens: tokens(["prompt_tokens", "input_tokens"]),
        output_tokens: tokens(["completion_tokens", "output_tokens"]),
        cost: usage["cost"].as_f64(),
    }
}

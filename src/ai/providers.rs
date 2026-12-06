//! OpenRouter and DeepSeek. Chat completions go through Rig (see `chat`); the key check, the model list and
//! Jev's Decisions API, which Rig doesn't cover, are plain HTTP.

use std::collections::BTreeMap;

use async_trait::async_trait;
use laravel::container::singleton;
use laravel::http::client::{self, PendingRequest, Response};
use laravel::stream::{StreamExt, try_stream};
use rig_core::providers::openrouter::extension::OpenRouterExt;
use rig_core::streaming::{Item, StreamEvent};
use serde_json::{Value, json};

use super::{
    AiClient, AiError, CatalogueModel, Chunk, Credentials, Decided, Decision, Generated, Generation, Image, JEV,
    Provider, TextStream, Usage, chat,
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
        let response = chat::model(credentials, model)
            .call(chat::request(provider, generation))
            .await
            .map_err(|error| chat::failure(provider, error))?;

        Ok(chat::generated(&response))
    }

    async fn stream(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<TextStream, AiError> {
        let provider = credentials.provider;
        let mut reply = chat::model(credentials, model)
            .stream(chat::request(provider, generation))
            .map_err(|error| chat::failure(provider, error))?;

        let text = try_stream! {
            while let Some(item) = reply.next().await {
                match item.map_err(|error| chat::failure(provider, error))? {
                    Item::Event(StreamEvent::Text { text, .. }) if !text.is_empty() => yield Chunk::Text(text),
                    _ => {}
                }
            }
            let finished = reply.partial();
            let extras = finished.extras_lossy::<OpenRouterExt>();
            let usage = chat::usage(&finished.usage, extras.cost);
            if !usage.is_empty() {
                yield Chunk::Usage(usage);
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
    let request =
        chat::request(provider, &generation).additional_params(json!({ "response_format": { "type": "json_object" } }));
    let reply = chat::model(credentials, model)
        .call(request)
        .await
        .map_err(|error| chat::failure(provider, error))?;
    let Generated { text, usage, .. } = chat::generated(&reply);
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

/// Chat completions name tokens prompt and completion; Jev names them input and output. OpenRouter adds the cost.
fn usage_of(usage: &Value) -> Usage {
    let tokens = |names: [&str; 2]| names.iter().find_map(|name| usage[*name].as_u64()).unwrap_or_default();

    Usage {
        input_tokens: tokens(["prompt_tokens", "input_tokens"]),
        output_tokens: tokens(["completion_tokens", "output_tokens"]),
        cost: usage["cost"].as_f64(),
    }
}

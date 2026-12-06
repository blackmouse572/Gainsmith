//! Chat completions on OpenRouter and DeepSeek, through Rig. Rig speaks OpenAI's chat format for both, so a
//! Generation becomes a Rig request and its reply comes back as Generated.

use std::collections::HashMap;

use rig_core::completion::{CompletionRequest, CompletionResponse, Cost, ToolDefinition};
use rig_core::driver::Model;
use rig_core::message::{
    AssistantContent, AssistantMessage, CallId, DocumentSourceKind, Message, MimeType, Origin, ToolName,
    ToolResultContent, UserContent,
};
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, DEEPSEEK, OPENROUTER};
use rig_core::providers::openrouter::extension::OpenRouterExt;
use rig_core::{ProviderError, ProviderResponseError};
use serde_json::{Value, json};

use super::transport::LaravelHttp;
use super::{AiError, Credentials, Generated, Generation, Image, Provider, Role, Source, Tool, ToolCall, Usage};

/// Pages one web search reads. OpenRouter bills each result, so a few keep the Member's cost low.
const WEB_RESULTS: u64 = 5;

/// The Member's chat model on their own key.
pub(super) fn model(credentials: &Credentials, model: &str) -> Model<Chat> {
    let dialect = match credentials.provider {
        Provider::OpenRouter => &OPENROUTER,
        Provider::DeepSeek => &DEEPSEEK,
    };

    OpenAIConfig::with_key(dialect, credentials.key.as_str())
        .connect(LaravelHttp)
        .chat(model)
}

/// A Generation as a Rig request: the system prompt first, then the turns, the app's tools and, on
/// OpenRouter, its web search server tool.
pub(super) fn request(provider: Provider, generation: &Generation) -> CompletionRequest {
    let mut turns = messages(&generation.messages);
    let prompt = turns.pop().unwrap_or_else(|| Message::user(""));
    let mut request = CompletionRequest::new(prompt)
        .messages(turns)
        .preamble(generation.system.clone());

    for tool in &generation.tools {
        let Ok(name) = ToolName::new(tool.name.clone()) else {
            continue;
        };
        request = request.tool(ToolDefinition::new(
            name,
            tool.description.clone(),
            tool.parameters.clone(),
        ));
    }
    if generation.web_search && provider == Provider::OpenRouter {
        request = request.additional_params(json!({
            "tools": [{ "type": "openrouter:web_search", "parameters": { "max_results": WEB_RESULTS } }],
        }));
    }

    request
}

pub(super) fn messages(messages: &[super::Message]) -> Vec<Message> {
    let names: HashMap<&str, &str> = messages
        .iter()
        .flat_map(|message| &message.tool_calls)
        .map(|call| (call.id.as_str(), call.name.as_str()))
        .collect();

    messages
        .iter()
        .filter_map(|message| match message.role {
            Role::User => {
                let mut content = vec![UserContent::text(message.text.clone())];
                content.extend(
                    message
                        .images
                        .iter()
                        .map(|image| UserContent::image_url(image.data_url(), None, None)),
                );
                Some(Message::User { content })
            }
            Role::Assistant if message.tool_calls.is_empty() => Some(Message::assistant(message.text.clone())),
            Role::Assistant => {
                let text = (!message.text.is_empty()).then(|| AssistantContent::text(message.text.clone()));
                let calls = message.tool_calls.iter().filter_map(|call| {
                    let name = ToolName::new(call.name.clone()).ok()?;
                    Some(AssistantContent::tool_call(
                        call.id.clone(),
                        name,
                        call.arguments.clone(),
                    ))
                });
                Some(Message::Assistant(AssistantMessage::new(
                    text.into_iter().chain(calls).collect(),
                )))
            }
            Role::Tool => {
                let id = message.tool_call_id.as_deref()?;
                let name = ToolName::new(*names.get(id)?).ok()?;
                Some(Message::User {
                    content: vec![UserContent::tool_result(
                        CallId::from_wire(id),
                        name,
                        vec![ToolResultContent::text(message.text.clone())],
                    )],
                })
            }
        })
        .collect()
}

pub(super) fn generated(response: &CompletionResponse) -> Generated {
    let extras = response.extras_lossy::<OpenRouterExt>();
    let tool_calls = response
        .tool_calls()
        .map(|call| ToolCall {
            id: call.id.to_string(),
            name: call.function.name.to_string(),
            arguments: call.function.arguments_value(),
        })
        .collect();

    Generated {
        text: response.text(),
        tool_calls,
        usage: usage(&response.usage, extras.cost),
        sources: sources(extras.annotations.as_deref().unwrap_or_default()),
    }
}

/// A Rig agent's request as a Generation, the inverse of [`request`], so the agent's model calls go through
/// the app's client. The system messages become the system prompt; documents are not read.
pub(super) fn generation(request: &CompletionRequest, web_search: bool) -> Generation {
    let mut system = Vec::new();
    let mut messages = Vec::new();
    for message in &request.chat_history {
        match &**message {
            Message::System { content } => system.push(content.clone()),
            Message::User { content } => messages.extend(user_turn(content)),
            Message::Assistant(turn) => {
                let calls = turn
                    .tool_calls()
                    .map(|call| ToolCall {
                        id: call.id.to_string(),
                        name: call.function.name.to_string(),
                        arguments: call.function.arguments_value(),
                    })
                    .collect();
                messages.push(super::Message::calling(&turn.text(), calls));
            }
        }
    }
    let tools = request
        .tools
        .iter()
        .map(|tool| Tool {
            name: tool.name.to_string(),
            description: tool.description.clone(),
            parameters: tool.parameters.clone(),
        })
        .collect();

    Generation {
        system: system.join("\n\n"),
        messages,
        tools,
        web_search,
    }
}

/// Rig carries tool results inside a user message; the app sends each as its own tool message, before the
/// message's text and photos.
fn user_turn(content: &[UserContent]) -> Vec<super::Message> {
    let mut turn: Vec<super::Message> = content
        .iter()
        .filter_map(|part| match part {
            UserContent::ToolResult(result) => Some(super::Message {
                role: Role::Tool,
                text: result.content.iter().map(|part| part.to_text("[image]")).collect(),
                images: Vec::new(),
                tool_calls: Vec::new(),
                tool_call_id: Some(result.call.to_string()),
            }),
            _ => None,
        })
        .collect();

    let text: Vec<&str> = content
        .iter()
        .filter_map(|part| match part {
            UserContent::Text(text) => Some(text.text()),
            _ => None,
        })
        .collect();
    let images: Vec<Image> = content
        .iter()
        .filter_map(|part| match part {
            UserContent::Image(image) => photo(image),
            _ => None,
        })
        .collect();
    if !text.is_empty() || !images.is_empty() {
        turn.push(super::Message {
            images,
            ..super::Message::user(&text.join("\n"))
        });
    }

    turn
}

/// A photo as base64, whether Rig holds it so or as the data URL [`messages`] sends.
fn photo(image: &rig_core::message::Image) -> Option<Image> {
    let (media_type, base64) = match &image.data {
        DocumentSourceKind::Base64(base64) => (image.media_type.as_ref()?.to_mime_type().to_owned(), base64.clone()),
        DocumentSourceKind::Url(url) => {
            let (media_type, base64) = url.strip_prefix("data:")?.split_once(";base64,")?;
            (media_type.to_owned(), base64.to_owned())
        }
        _ => return None,
    };

    Some(Image { media_type, base64 })
}

/// A Generated as the Rig reply an agent reads, the inverse of [`generated`]: its text, its tool calls and
/// what it spent.
pub(super) fn response(generated: &Generated, provider: Provider, model: &str) -> CompletionResponse {
    let text = (!generated.text.is_empty()).then(|| AssistantContent::text(generated.text.clone()));
    let calls = generated.tool_calls.iter().filter_map(|call| {
        let name = ToolName::new(call.name.clone()).ok()?;
        Some(AssistantContent::tool_call(
            call.id.clone(),
            name,
            call.arguments.clone(),
        ))
    });
    let mut usage = rig_core::completion::Usage::new()
        .input_tokens(generated.usage.input_tokens)
        .output_tokens(generated.usage.output_tokens);
    usage.cost = generated.usage.cost.map(Cost::from_total);

    CompletionResponse::new(
        text.into_iter().chain(calls).collect(),
        usage,
        Origin::new("gainsmith", provider.name(), model),
        Value::Null,
    )
}

/// Rig's token counts, and the cost OpenRouter reports.
pub(super) fn usage(usage: &rig_core::completion::Usage, reported_cost: Option<f64>) -> Usage {
    Usage {
        input_tokens: usage.input_tokens.unwrap_or_default(),
        output_tokens: usage.output_tokens.unwrap_or_default(),
        cost: usage.cost.as_ref().map(|cost| cost.total).or(reported_cost),
    }
}

/// The pages OpenRouter's web search cited, once each, from the message's `url_citation` annotations.
fn sources(annotations: &[Value]) -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for citation in annotations
        .iter()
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

/// A Rig failure as one the Member can act on: a refused key and an empty account ask for a new key.
pub(super) fn failure(provider: Provider, error: ProviderError) -> AiError {
    match error {
        ProviderError::InvalidAuthentication(reply) => AiError::Rejected {
            provider,
            status: reply.status.map_or(401, |status| status.as_u16()),
        },
        ProviderError::ProviderResponse(reply) => replied(provider, &reply),
        ProviderError::Http(_) | ProviderError::Stalled(_) | ProviderError::Truncated => {
            AiError::Unreachable { provider }
        }
        ProviderError::Json(_) | ProviderError::Response(_) => AiError::Malformed { provider },
        error => AiError::Provider {
            provider,
            status: 0,
            message: error.to_string(),
        },
    }
}

fn replied(provider: Provider, reply: &ProviderResponseError) -> AiError {
    let status = reply.status.map_or(0, |status| status.as_u16());
    if status == 401 || status == 403 {
        return AiError::Rejected { provider, status };
    }
    if status == 402 {
        return AiError::OutOfCredit { provider };
    }

    let body: Value = serde_json::from_str(&reply.body).unwrap_or_default();
    let message = body["error"]["message"]
        .as_str()
        .or_else(|| body["detail"]["message"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| reply.body.clone());
    if matches!(status, 400 | 413 | 422) && message.to_ascii_lowercase().contains("image") {
        return AiError::Photo { provider, message };
    }

    AiError::Provider {
        provider,
        status,
        message,
    }
}

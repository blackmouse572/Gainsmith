//! The provider-agnostic AI client (ADR 0001, ADR 0002). Every call runs on the Member's own key.
//!
//! [`AiClient`] is the seam: handlers take `Inject<dyn AiClient>`, the app registers
//! [`ProviderClient`] for OpenRouter and DeepSeek, and tests swap in [`FakeAi`].

mod agent_loop;
mod catalogue;
mod chat;
mod fake;
mod providers;
mod transport;

use std::collections::BTreeMap;
use std::fmt;

use async_trait::async_trait;
use laravel::prelude::*;
use laravel::stream::BoxStream;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use agent_loop::{AgentError, AgentLoop, Ran};
pub use catalogue::{CatalogueModel, default_models};
pub use fake::{FakeAi, FakeCall};
pub use providers::ProviderClient;

/// Jev, the decision model OpenRouter offers through its Decisions API.
pub const JEV: &str = "typesafe/jev-1.14";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    OpenRouter,
    DeepSeek,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Provider::OpenRouter => "OpenRouter",
            Provider::DeepSeek => "DeepSeek",
        }
    }
}

/// A provider and the Member's key for it. `Debug` never prints the key.
#[derive(Clone)]
pub struct Credentials {
    pub provider: Provider,
    pub key: String,
}

impl Credentials {
    pub fn new(provider: Provider, key: &str) -> Self {
        Self {
            provider,
            key: key.to_owned(),
        }
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("provider", &self.provider)
            .field("key", &"[redacted]")
            .finish()
    }
}

/// An image sent along with a message, as base64.
#[derive(Clone, Debug)]
pub struct Image {
    pub media_type: String,
    pub base64: String,
}

impl Image {
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.media_type, self.base64)
    }
}

/// One choice the decision model may pick, with what it means.
#[derive(Clone, Debug)]
pub struct DecisionOption {
    pub key: String,
    pub description: String,
}

/// A question with fixed answers, for the decision model.
#[derive(Clone, Debug, Default)]
pub struct Decision {
    pub context: String,
    pub question: String,
    pub options: Vec<DecisionOption>,
    pub images: Vec<Image>,
}

impl Decision {
    pub fn new(question: &str) -> Self {
        Self {
            question: question.to_owned(),
            ..Self::default()
        }
    }

    pub fn context(mut self, context: &str) -> Self {
        self.context = context.to_owned();
        self
    }

    pub fn option(mut self, key: &str, description: &str) -> Self {
        self.options.push(DecisionOption {
            key: key.to_owned(),
            description: description.to_owned(),
        });
        self
    }

    pub fn image(mut self, image: Image) -> Self {
        self.images.push(image);
        self
    }
}

/// The picked option and the probability of every option.
#[derive(Clone, Debug, PartialEq)]
pub struct Decided {
    pub choice: String,
    pub probabilities: BTreeMap<String, f64>,
    pub usage: Usage,
}

impl Decided {
    pub fn confidence(&self) -> f64 {
        self.probabilities.get(&self.choice).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    /// The result of a tool call, sent back so the model can use it.
    Tool,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub role: Role,
    pub text: String,
    pub images: Vec<Image>,
    /// The tools an assistant message called.
    pub tool_calls: Vec<ToolCall>,
    /// The call a tool message answers.
    pub tool_call_id: Option<String>,
}

impl Message {
    pub fn user(text: &str) -> Self {
        Self {
            role: Role::User,
            text: text.to_owned(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    pub fn assistant(text: &str) -> Self {
        Self {
            role: Role::Assistant,
            text: text.to_owned(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    /// The model's turn that asked for these tool calls.
    pub fn calling(text: &str, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            tool_calls,
            ..Self::assistant(text)
        }
    }

    /// What a tool returned for `call`.
    pub fn tool_result(call: &ToolCall, result: &Value) -> Self {
        Self {
            role: Role::Tool,
            text: result.to_string(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: Some(call.id.clone()),
        }
    }

    pub fn image(mut self, image: Image) -> Self {
        self.images.push(image);
        self
    }
}

/// A function the main model may call, described by a JSON Schema.
#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Clone, Debug, Default)]
pub struct Generation {
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<Tool>,
    /// Lets the model search the web while it writes. Only OpenRouter runs it, as its web search server tool.
    pub web_search: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// Tokens a call spent, and its cost in US dollars when the provider reports one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost: Option<f64>,
}

impl Usage {
    pub fn tokens(input_tokens: u64, output_tokens: u64) -> Self {
        Self {
            input_tokens,
            output_tokens,
            cost: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.input_tokens == 0 && self.output_tokens == 0 && self.cost.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generated {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub usage: Usage,
    /// The web pages a web search found and the reply cites.
    pub sources: Vec<Source>,
}

/// A web page the reply drew on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub url: String,
    pub title: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("{} rejected this key ({status}). It may be cut short: copy the whole key and paste it again.", provider.name())]
    Rejected { provider: Provider, status: u16 },
    #[error("{} says your credit has run out. Top it up, then test the connection.", provider.name())]
    OutOfCredit { provider: Provider },
    #[error("{} returned an error ({status}): {message}", provider.name())]
    Provider {
        provider: Provider,
        status: u16,
        message: String,
    },
    #[error("{} couldn't read this photo. Try another photo, or tell me in a few words.", provider.name())]
    Photo { provider: Provider, message: String },
    #[error("Couldn't reach {}. Check your connection and try again.", provider.name())]
    Unreachable { provider: Provider },
    #[error("{} sent a reply Gainsmith couldn't read.", provider.name())]
    Malformed { provider: Provider },
}

impl AiError {
    /// Only the Member can fix these, in Settings: the key is wrong or the account is empty.
    pub fn needs_new_key(&self) -> bool {
        matches!(self, AiError::Rejected { .. } | AiError::OutOfCredit { .. })
    }
}

/// A piece of a streamed reply: text as it is written, then what the reply spent.
#[derive(Clone, Debug, PartialEq)]
pub enum Chunk {
    Text(String),
    Usage(Usage),
}

pub type TextStream = BoxStream<'static, Result<Chunk, AiError>>;

#[async_trait]
pub trait AiClient: Send + Sync {
    /// Confirms the key works without spending tokens.
    async fn check(&self, credentials: &Credentials) -> Result<(), AiError>;

    /// The provider's live model list, with prices and what each model can do.
    async fn catalogue(&self, credentials: &Credentials) -> Result<Vec<CatalogueModel>, AiError>;

    /// Picks one option with a probability for each. `None` when the model declines to answer.
    async fn decide(
        &self,
        credentials: &Credentials,
        model: &str,
        decision: &Decision,
    ) -> Result<Option<Decided>, AiError>;

    /// A reply with optional tool calls.
    async fn generate(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<Generated, AiError>;

    /// The reply's text as it is written, ending with its usage when the provider reports it.
    async fn stream(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<TextStream, AiError>;
}

//! A Rig agent whose model calls go through [`AiClient`], so its tool loop runs on the Member's own key in
//! production and on `FakeAi`'s script in tests. Rig drives the turns and runs the tools; every model call is
//! one `generate`, whose usage and web sources are kept here for the caller to record.

use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use rig_agent::completion::PromptError;
use rig_agent::handlers::Handlers;
use rig_agent::tool::{DynamicTool, Tool};
use rig_agent::{AgentBuilder, AgentRunner};
use rig_core::completion::{ModelRef, ProviderCapabilities};
use rig_core::effect::{Answered, EffectKind, FamilyDescriptor, HandlerDescriptor, HandlerKey, family};
use rig_core::serve::{Dispatch, Reply, Serve};
use rig_core::{ErrorKind, ErrorReport};

use super::{AiClient, AiError, Credentials, Message, Source, Usage, chat};

const MODEL_KEY: &str = "model:main";

/// A tool loop on the Member's main model: a system prompt, the tools the model may call and, on OpenRouter,
/// web search.
pub struct AgentLoop {
    model: MainModel,
    builder: AgentBuilder,
    handlers: Handlers,
}

/// What a run answered and what each of its model calls spent. Calls made before a failure still cost the
/// Member, so `usages` is filled either way.
#[derive(Debug)]
pub struct Ran {
    pub reply: Result<String, AgentError>,
    pub usages: Vec<Usage>,
    pub sources: Vec<Source>,
}

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Ai(#[from] AiError),
    #[error("the model kept calling tools past {0} turns")]
    MaxTurns(usize),
    #[error("the agent run failed: {0}")]
    Run(String),
    /// Recording a call's usage failed.
    #[error("{0}")]
    App(laravel::Error),
}

/// Saves one model call's usage as soon as the call is back.
type Recorder = Arc<dyn Fn(Usage) -> Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>> + Send + Sync>;

impl AgentLoop {
    pub fn new(client: Arc<dyn AiClient>, credentials: Credentials, model: &str) -> Self {
        let handlers = Handlers::default();
        let builder = AgentBuilder::over_handlers(handlers.clone(), "gainsmith", HandlerKey::from(MODEL_KEY));

        Self {
            model: MainModel {
                client,
                credentials,
                model: model.to_owned(),
                web_search: false,
                record: None,
                spent: Arc::default(),
            },
            builder,
            handlers,
        }
    }

    pub fn system(mut self, system: &str) -> Self {
        self.builder = self.builder.preamble(system);
        self
    }

    pub fn tool(mut self, tool: impl Tool + 'static) -> Self {
        self.builder = self.builder.tool(tool);
        self
    }

    /// A tool whose name and schema are only known at runtime.
    pub fn dynamic_tool(mut self, tool: DynamicTool) -> Self {
        self.builder = self.builder.dynamic_tool(tool);
        self
    }

    /// Lets the model search the web on every call. Only OpenRouter runs it.
    pub fn web_search(mut self) -> Self {
        self.model.web_search = true;
        self
    }

    /// Records each model call's usage as it comes back, so a run cancelled midway, as a Stop does, still counts
    /// the calls it made.
    pub fn on_usage<F, Fut>(mut self, record: F) -> Self
    where
        F: Fn(Usage) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.model.record = Some(Arc::new(move |usage| Box::pin(record(usage))));
        self
    }

    /// Answers the last of `messages`, the ones before it being the conversation so far, in at most
    /// `max_turns` model calls. Dropping the future cancels the run, the tool calls in flight with it.
    pub async fn run(self, messages: &[Message], max_turns: usize) -> Ran {
        let spent = Arc::clone(&self.model.spent);
        let reply = self.answer(messages, max_turns).await;
        let mut spent = lock(&spent);
        // Rig reports a failed model call as a plain report; the client's own error says whether the Member
        // must fix their key.
        let reply = reply.map_err(|error| {
            spent
                .failure
                .take()
                .map(AgentError::Ai)
                .or_else(|| spent.unrecorded.take().map(AgentError::App))
                .unwrap_or(error)
        });

        Ran {
            reply,
            usages: std::mem::take(&mut spent.usages),
            sources: std::mem::take(&mut spent.sources),
        }
    }

    async fn answer(self, messages: &[Message], max_turns: usize) -> Result<String, AgentError> {
        self.handlers
            .register(MODEL_KEY, self.model)
            .map_err(|report| AgentError::Run(report.to_string()))?;
        let mut turns = chat::messages(messages);
        let prompt = turns
            .pop()
            .ok_or_else(|| AgentError::Run("an agent run needs a message to answer".to_owned()))?;
        let runner: AgentRunner = self.builder.build().prompt(prompt).history(turns).max_turns(max_turns);

        match runner.await {
            Ok(response) => Ok(response.output()),
            Err(PromptError::MaxTurns { max_turns, .. }) => Err(AgentError::MaxTurns(max_turns)),
            Err(error) => Err(AgentError::Run(error.to_string())),
        }
    }
}

#[derive(Default)]
struct Spent {
    usages: Vec<Usage>,
    sources: Vec<Source>,
    failure: Option<AiError>,
    unrecorded: Option<laravel::Error>,
}

fn lock(spent: &Mutex<Spent>) -> std::sync::MutexGuard<'_, Spent> {
    spent.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The agent's completion handler: each model call Rig makes becomes one `generate` on the app's client.
struct MainModel {
    client: Arc<dyn AiClient>,
    credentials: Credentials,
    model: String,
    web_search: bool,
    record: Option<Recorder>,
    spent: Arc<Mutex<Spent>>,
}

impl Serve for MainModel {
    type Family = family::Completion;

    fn descriptor(&self) -> HandlerDescriptor {
        HandlerDescriptor {
            key: HandlerKey::from(MODEL_KEY),
            family: FamilyDescriptor::Completion {
                model: ModelRef::new(self.model.as_str()),
                capabilities: ProviderCapabilities::new(),
            },
            layers: Vec::new(),
        }
    }

    async fn serve(&self, kind: EffectKind, _dispatch: Dispatch) -> Reply {
        let EffectKind::Completion { request, .. } = kind else {
            return Reply::Outcome(Err(ErrorReport::new(
                ErrorKind::HandlerUnavailable,
                format!("the main model cannot serve a `{}` effect", kind.name()),
            )));
        };
        let generation = chat::generation(&request, self.web_search);
        let generated = self.client.generate(&self.credentials, &self.model, &generation).await;
        if let (Ok(generated), Some(record)) = (&generated, &self.record)
            && let Err(error) = record(generated.usage).await
        {
            let report = ErrorReport::new(ErrorKind::Internal, error.to_string());
            lock(&self.spent).unrecorded = Some(error);
            return Reply::Outcome(Err(report));
        }

        let mut spent = lock(&self.spent);
        match generated {
            Ok(generated) => {
                spent.usages.push(generated.usage);
                for source in &generated.sources {
                    if !spent.sources.iter().any(|kept| kept.url == source.url) {
                        spent.sources.push(source.clone());
                    }
                }
                let response = chat::response(&generated, self.credentials.provider, &self.model);
                Reply::Outcome(Ok(Answered::Completion(Arc::new(response))))
            }
            Err(error) => {
                let report = ErrorReport::new(ErrorKind::Provider, error.to_string());
                spent.failure = Some(error);
                Reply::Outcome(Err(report))
            }
        }
    }
}

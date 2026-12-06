//! A scripted AI provider for tests. Swap it in with
//! `app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>)`.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use async_trait::async_trait;
use laravel::stream::{self, StreamExt};

use super::{
    AiClient, AiError, CatalogueModel, Chunk, Credentials, Decided, Decision, Generated, Generation, Provider,
    TextStream, Usage,
};

/// What the app asked the fake, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum FakeCall {
    Check {
        key: String,
    },
    Catalogue {
        key: String,
    },
    Decide {
        key: String,
        model: String,
        question: String,
    },
    /// `images` counts the photos sent with the messages.
    Generate {
        model: String,
        images: usize,
    },
    Stream {
        model: String,
    },
}

#[derive(Default)]
pub struct FakeAi {
    rejected_keys: Mutex<Vec<String>>,
    empty_keys: Mutex<Vec<String>>,
    spend: Mutex<Usage>,
    decisions: Mutex<VecDeque<Option<Decided>>>,
    replies: Mutex<VecDeque<Generated>>,
    calls: Mutex<Vec<FakeCall>>,
    generations: Mutex<Vec<Generation>>,
    asked: Mutex<Vec<Decision>>,
}

impl FakeAi {
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers `check` for this key with a 401, as a provider does for a bad key.
    pub fn rejecting(self, key: &str) -> Self {
        self.rejected_keys.lock().unwrap().push(key.to_owned());
        self
    }

    /// Answers every call but `check` for this key with a 402, as a provider does when the credit runs out.
    pub fn out_of_credit(self, key: &str) -> Self {
        self.empty_keys.lock().unwrap().push(key.to_owned());
        self
    }

    /// Every decision, generation and stream reports spending this.
    pub fn spends(self, usage: Usage) -> Self {
        *self.spend.lock().unwrap() = usage;
        self
    }

    /// Queues the next decision: `choice` with `probability`, the rest shared among the other options.
    pub fn decides(self, choice: &str, probability: f64) -> Self {
        let probabilities = BTreeMap::from([(choice.to_owned(), probability)]);
        self.decisions.lock().unwrap().push_back(Some(Decided {
            choice: choice.to_owned(),
            probabilities,
            usage: Usage::default(),
        }));
        self
    }

    /// Queues a decision the model declines to answer.
    pub fn refuses(self) -> Self {
        self.decisions.lock().unwrap().push_back(None);
        self
    }

    /// Queues the next generated reply.
    pub fn replies(self, generated: Generated) -> Self {
        self.replies.lock().unwrap().push_back(generated);
        self
    }

    pub fn calls(&self) -> Vec<FakeCall> {
        self.calls.lock().unwrap().clone()
    }

    /// Every generation the app asked for, in order, with the messages and tools it sent.
    pub fn generations(&self) -> Vec<Generation> {
        self.generations.lock().unwrap().clone()
    }

    /// Every decision the app asked for, in order, with its context.
    pub fn decisions(&self) -> Vec<Decision> {
        self.asked.lock().unwrap().clone()
    }

    fn record(&self, call: FakeCall) {
        self.calls.lock().unwrap().push(call);
    }

    fn rejects(&self, credentials: &Credentials) -> Result<(), AiError> {
        if self.rejected_keys.lock().unwrap().contains(&credentials.key) {
            return Err(AiError::Rejected {
                provider: credentials.provider,
                status: 401,
            });
        }

        Ok(())
    }

    fn charges(&self, credentials: &Credentials) -> Result<Usage, AiError> {
        self.rejects(credentials)?;
        if self.empty_keys.lock().unwrap().contains(&credentials.key) {
            return Err(AiError::OutOfCredit {
                provider: credentials.provider,
            });
        }

        Ok(*self.spend.lock().unwrap())
    }

    /// A small catalogue per provider: models that can and can't be the main model.
    pub fn catalogue_for(provider: Provider) -> Vec<CatalogueModel> {
        match provider {
            Provider::OpenRouter => vec![
                CatalogueModel::jev(),
                CatalogueModel::new("anthropic/claude-sonnet-4.5", "Claude Sonnet 4.5")
                    .priced(3.0, 15.0)
                    .sees_photos()
                    .uses_tools(),
                CatalogueModel::new("google/gemini-2.5-flash", "Gemini 2.5 Flash")
                    .priced(0.3, 2.5)
                    .sees_photos()
                    .uses_tools(),
                CatalogueModel::new("deepseek/deepseek-v3.2", "DeepSeek V3.2")
                    .priced(0.28, 0.42)
                    .uses_tools(),
            ],
            Provider::DeepSeek => vec![
                CatalogueModel::new("deepseek-flash", "DeepSeek Flash")
                    .priced(0.3, 1.2)
                    .sees_photos()
                    .uses_tools(),
                CatalogueModel::new("deepseek-chat", "DeepSeek Chat")
                    .priced(0.28, 0.42)
                    .uses_tools(),
            ],
        }
    }
}

#[async_trait]
impl AiClient for FakeAi {
    async fn check(&self, credentials: &Credentials) -> Result<(), AiError> {
        self.record(FakeCall::Check {
            key: credentials.key.clone(),
        });
        self.rejects(credentials)
    }

    async fn catalogue(&self, credentials: &Credentials) -> Result<Vec<CatalogueModel>, AiError> {
        self.record(FakeCall::Catalogue {
            key: credentials.key.clone(),
        });
        self.rejects(credentials)?;

        Ok(Self::catalogue_for(credentials.provider))
    }

    async fn decide(
        &self,
        credentials: &Credentials,
        model: &str,
        decision: &Decision,
    ) -> Result<Option<Decided>, AiError> {
        self.record(FakeCall::Decide {
            key: credentials.key.clone(),
            model: model.to_owned(),
            question: decision.question.clone(),
        });
        self.asked.lock().unwrap().push(decision.clone());
        let usage = self.charges(credentials)?;

        let Some(mut decided) = self
            .decisions
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| first_option(decision))
        else {
            return Ok(None);
        };
        let rest = (1.0 - decided.confidence()) / decision.options.len().saturating_sub(1).max(1) as f64;
        for option in &decision.options {
            decided.probabilities.entry(option.key.clone()).or_insert(rest);
        }
        decided.usage = usage;

        Ok(Some(decided))
    }

    async fn generate(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<Generated, AiError> {
        self.record(FakeCall::Generate {
            model: model.to_owned(),
            images: generation.messages.iter().map(|message| message.images.len()).sum(),
        });
        self.generations.lock().unwrap().push(generation.clone());
        let usage = self.charges(credentials)?;

        let mut generated = self.replies.lock().unwrap().pop_front().unwrap_or_default();
        generated.usage = usage;

        Ok(generated)
    }

    async fn stream(
        &self,
        credentials: &Credentials,
        model: &str,
        generation: &Generation,
    ) -> Result<TextStream, AiError> {
        self.record(FakeCall::Stream {
            model: model.to_owned(),
        });
        self.generations.lock().unwrap().push(generation.clone());
        let usage = self.charges(credentials)?;

        let text = self.replies.lock().unwrap().pop_front().unwrap_or_default().text;
        let mut chunks: Vec<Result<Chunk, AiError>> = text
            .split_inclusive(' ')
            .map(|word| Ok(Chunk::Text(word.to_owned())))
            .collect();
        if !usage.is_empty() {
            chunks.push(Ok(Chunk::Usage(usage)));
        }

        Ok(stream::iter(chunks).boxed())
    }
}

/// With nothing queued, the fake picks the first option with full confidence.
fn first_option(decision: &Decision) -> Option<Decided> {
    let option = decision.options.first()?;

    Some(Decided {
        choice: option.key.clone(),
        probabilities: BTreeMap::from([(option.key.clone(), 1.0)]),
        usage: Usage::default(),
    })
}

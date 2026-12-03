use laravel::crypt::Encrypted;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::ai::{Credentials, Provider};

/// A Member's own AI key and the two models it runs (ADR 0001). Keys never leave the server.
///
/// A DeepSeek Member may add an OpenRouter key used only for Jev decisions (ADR 0002); without one, the
/// main model decides too.
#[model(table = "ai_connections")]
pub struct AiConnection {
    pub id: i64,
    pub user_id: i64,
    pub provider: Provider,
    #[serde(skip)]
    pub api_key: Encrypted<String>,
    pub key_last4: String,
    pub decision_model: Option<String>,
    pub main_model: Option<String>,
    pub checked_at: Option<Timestamp>,
    #[serde(skip)]
    pub jev_key: Option<Encrypted<String>>,
    pub jev_key_last4: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AiConnection {
    pub async fn of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::user_id.eq(member_id)).await
    }

    pub fn credentials(&self) -> Credentials {
        Credentials::new(self.provider, self.api_key.as_str())
    }

    /// The key the decision model runs on: the extra OpenRouter key when Jev decides for a DeepSeek Member.
    pub fn decision_credentials(&self) -> Credentials {
        match &self.jev_key {
            Some(key) if self.provider == Provider::DeepSeek => Credentials::new(Provider::OpenRouter, key.as_str()),
            _ => self.credentials(),
        }
    }

    /// A DeepSeek Member with an extra OpenRouter key, so Jev makes the decisions.
    pub fn has_jev_key(&self) -> bool {
        self.provider == Provider::DeepSeek && self.jev_key.is_some()
    }

    /// Both models picked, so the agent can run.
    pub fn is_ready(&self) -> bool {
        self.decision_model.is_some() && self.main_model.is_some()
    }

    /// What pages may show about the connection: never the key itself.
    pub fn summary(&self) -> ConnectionSummary {
        ConnectionSummary {
            provider: self.provider,
            key_last4: self.key_last4.clone(),
            decision_model: self.decision_model.clone(),
            main_model: self.main_model.clone(),
            checked_at: self.checked_at,
            jev_key_last4: self.jev_key_last4.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ConnectionSummary {
    pub provider: Provider,
    pub key_last4: String,
    pub decision_model: Option<String>,
    pub main_model: Option<String>,
    pub checked_at: Option<Timestamp>,
    pub jev_key_last4: Option<String>,
}

/// The last four characters, the only part of a key the app ever shows.
pub fn last4(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

#[factory(AiConnection)]
pub struct AiConnectionFactory;

impl AiConnectionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AiConnection> {
        create!(AiConnection {
            provider: Provider::OpenRouter,
            api_key: "sk-or-v1-test-key-7f3a",
            key_last4: "7f3a",
            decision_model: Some(crate::ai::JEV),
            main_model: Some("anthropic/claude-sonnet-4.5"),
            ..
        })
    }
}

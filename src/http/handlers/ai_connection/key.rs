use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::ai::{AiClient, Credentials, Provider, default_models};
use crate::jobs::ProcessMessage;
use crate::models::{AiConnection, User, last4};
use crate::onboarding::Step;

#[laravel::input]
#[validate(authenticated)]
pub struct ProviderKey {
    #[validate(required)]
    pub provider: Provider,
    #[validate(required, max_length(500), label = "API key")]
    pub api_key: String,
}

/// Saves a new or replacement key, but only once the provider accepts it, then retries messages it held up.
pub async fn update(
    member: Authenticated<User>,
    ai: Inject<dyn AiClient>,
    Valid(form): Valid<ProviderKey>,
) -> laravel::Result<Redirect> {
    let key = form.api_key.trim();
    let credentials = Credentials::new(form.provider, key);
    if let Err(error) = ai.check(&credentials).await {
        invalid!(api_key => error.to_string());
    }

    let catalogue = ai.catalogue(&credentials).await.unwrap_or_default();
    let (decision_model, main_model) = default_models(form.provider, &catalogue);
    let checked_at = laravel::now().timestamp();

    match AiConnection::of(member.id).await? {
        // A replacement key for the same provider keeps the models the Member picked.
        Some(mut connection) if connection.provider == form.provider && connection.is_ready() => {
            update!(connection {
                api_key: key,
                key_last4: last4(key),
                checked_at: Some(checked_at)
            })
            .await?;
        }
        Some(mut connection) => {
            update!(connection {
                provider: form.provider,
                api_key: key,
                key_last4: last4(key),
                decision_model,
                main_model,
                checked_at: Some(checked_at),
                // The extra OpenRouter key only serves a DeepSeek connection.
                jev_key: None::<String>,
                jev_key_last4: None::<String>,
            })
            .await?;
        }
        None => {
            create!(AiConnection {
                user_id: member.id,
                provider: form.provider,
                api_key: key,
                key_last4: last4(key),
                decision_model,
                main_model,
                checked_at: Some(checked_at),
            })
            .await?;
        }
    }
    ProcessMessage::retry_awaiting_key(member.id).await?;

    Ok(Redirect::back())
}

/// Removes the key. The app is locked again until a working key is saved.
pub async fn destroy(member: Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(connection) = AiConnection::of(member.id).await? {
        connection.delete().await?;
    }

    Ok(Redirect::to(Step::AiConnection.path()))
}

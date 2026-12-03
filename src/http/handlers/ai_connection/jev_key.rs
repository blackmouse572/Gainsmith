//! The optional OpenRouter key a DeepSeek Member adds so Jev makes the decisions (ADR 0001, ADR 0002).

use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::ai::{AiClient, Credentials, JEV, Provider};
use crate::models::{AiConnection, User, last4};
use crate::onboarding::Step;

#[laravel::input]
#[validate(authenticated)]
pub struct JevKey {
    #[validate(required, max_length(500), label = "OpenRouter key")]
    pub jev_key: String,
}

/// Saves the key once OpenRouter accepts it and hands decisions to Jev. The main model stays as it is.
pub async fn update(
    member: Authenticated<User>,
    ai: Inject<dyn AiClient>,
    Valid(form): Valid<JevKey>,
) -> laravel::Result<Redirect> {
    let Some(mut connection) = AiConnection::of(member.id).await? else {
        return Ok(Redirect::to(Step::AiConnection.path()));
    };
    if connection.provider != Provider::DeepSeek {
        invalid!(jev_key => "Your OpenRouter connection already runs Jev.");
    }

    let key = form.jev_key.trim();
    if let Err(error) = ai.check(&Credentials::new(Provider::OpenRouter, key)).await {
        invalid!(jev_key => error.to_string());
    }

    update!(connection {
        jev_key: Some(key),
        jev_key_last4: Some(last4(key)),
        decision_model: Some(JEV),
    })
    .await?;

    Ok(Redirect::back())
}

/// Removes the key. The main model makes the decisions again.
pub async fn destroy(member: Authenticated<User>) -> laravel::Result<Redirect> {
    let Some(mut connection) = AiConnection::of(member.id).await? else {
        return Ok(Redirect::to(Step::AiConnection.path()));
    };

    let main_model = connection.main_model.clone();
    update!(connection {
        jev_key: None::<String>,
        jev_key_last4: None::<String>,
        decision_model: main_model,
    })
    .await?;

    Ok(Redirect::back())
}

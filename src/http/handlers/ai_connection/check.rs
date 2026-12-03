use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::ai::AiClient;
use crate::jobs::ProcessMessage;
use crate::models::{AiConnection, User};
use crate::onboarding::Step;

/// Test connection: asks the provider whether the saved key still works, and retries held messages when it does.
pub async fn store(member: Authenticated<User>, ai: Inject<dyn AiClient>) -> laravel::Result<Redirect> {
    let Some(mut connection) = AiConnection::of(member.id).await? else {
        return Ok(Redirect::to(Step::AiConnection.path()));
    };

    if let Err(error) = ai.check(&connection.credentials()).await {
        invalid!(api_key => error.to_string());
    }
    update!(connection {
        checked_at: Some(laravel::now().timestamp())
    })
    .await?;
    ProcessMessage::retry_awaiting_key(member.id).await?;

    Ok(Redirect::back())
}

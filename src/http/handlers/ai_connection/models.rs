use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::ai::{AiClient, JEV};
use crate::models::{AiConnection, User};
use crate::onboarding::Step;

#[laravel::input]
#[validate(authenticated)]
pub struct ModelChoice {
    #[validate(required, max_length(200), label = "decision model")]
    pub decision_model: String,
    #[validate(required, max_length(200), label = "main model")]
    pub main_model: String,
}

/// Picks the decision and main models from the provider's live catalogue.
pub async fn update(
    member: Authenticated<User>,
    ai: Inject<dyn AiClient>,
    Valid(choice): Valid<ModelChoice>,
) -> laravel::Result<Redirect> {
    let Some(mut connection) = AiConnection::of(member.id).await? else {
        return Ok(Redirect::to(Step::AiConnection.path()));
    };

    let catalogue = match ai.catalogue(&connection.credentials()).await {
        Ok(catalogue) => catalogue,
        Err(error) => invalid!(main_model => error.to_string()),
    };
    let listed = |id: &str| catalogue.iter().find(|model| model.id == id);
    const UNLISTED: &str = "That model isn't in your provider's list. Pick another.";

    // With an extra OpenRouter key, Jev decides until the Member removes that key.
    let decision_error = if connection.has_jev_key() {
        (choice.decision_model != JEV)
            .then_some("Jev makes your decisions. Remove your OpenRouter key to pick another.")
    } else {
        listed(&choice.decision_model).is_none().then_some(UNLISTED)
    };
    let main_error = match listed(&choice.main_model) {
        None => Some(UNLISTED),
        Some(model) if !model.can_be_main() => {
            Some("Your main model must read photos and use tools. Pick one marked \u{201c}sees photos\u{201d}.")
        }
        Some(_) => None,
    };
    match (decision_error, main_error) {
        (Some(decision), Some(main)) => invalid!(decision_model => decision, main_model => main),
        (Some(decision), None) => invalid!(decision_model => decision),
        (None, Some(main)) => invalid!(main_model => main),
        (None, None) => {}
    }

    update!(connection {
        decision_model: Some(choice.decision_model),
        main_model: Some(choice.main_model)
    })
    .await?;

    Ok(Redirect::back())
}

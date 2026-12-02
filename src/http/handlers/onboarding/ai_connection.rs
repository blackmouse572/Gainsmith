use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::ai::AiClient;
use crate::http::handlers::ai_connection::ConnectionPage;
use crate::models::User;
use crate::onboarding::Step;

pub async fn edit(member: Authenticated<User>, ai: Inject<dyn AiClient>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Connect your AI"));
    let page = ConnectionPage::for_member(member.id, &*ai).await?;

    Ok(inertia::render(
        "onboarding/ConnectAi",
        props! { progress => Step::AiConnection.progress(), ai => page },
    ))
}

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::ai::AiClient;
use crate::http::handlers::ai_connection::ConnectionPage;
use crate::models::{MonthOfUsage, User};

pub async fn show(member: Authenticated<User>, ai: Inject<dyn AiClient>) -> laravel::Result<Page> {
    head::merge(Head::new().title("AI providers"));
    let page = ConnectionPage::for_member(member.id, &*ai).await?;
    let usage = match &page.connection {
        Some(connection) => {
            Some(MonthOfUsage::of(member.id, &member.time_zone, connection.provider, &page.models).await?)
        }
        None => None,
    };

    Ok(inertia::render("settings/AiProviders", props! { ai => page, usage }))
}

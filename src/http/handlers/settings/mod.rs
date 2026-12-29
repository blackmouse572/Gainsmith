pub mod account;
pub mod ai_providers;
pub mod export;
pub mod meal_photos;
pub mod preferences;
pub mod quiet_hours;
pub mod sessions;
pub mod shortcut;
pub mod target_suggestions;
pub mod targets;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::models::{AiConnection, DailyTarget, ShortcutKey, User};

/// Settings' section list with a summary of each, the page a phone opens first. Wider screens go straight on to
/// Preferences, with the list beside it.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Settings"));

    let provider = AiConnection::of(member.id)
        .await?
        .map(|connection| connection.provider.name());
    let calories = DailyTarget::current(member.id).await?.map(|target| target.calories);

    let has_shortcut = ShortcutKey::of(member.id).await?.is_some();

    Ok(inertia::render(
        "settings/Index",
        props! { provider, calories, has_shortcut },
    ))
}

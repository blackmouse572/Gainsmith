pub mod account;
pub mod ai_providers;
pub mod quiet_hours;
pub mod target_suggestions;
pub mod targets;

use laravel::prelude::*;

/// AI providers opens first until the Preferences section exists.
pub async fn show() -> Redirect {
    redirect!(ai_providers::show)
}

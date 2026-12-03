pub mod account;
pub mod ai_providers;

use laravel::prelude::*;

/// AI providers opens first until the Preferences section exists.
pub async fn show() -> Redirect {
    redirect!(ai_providers::show)
}

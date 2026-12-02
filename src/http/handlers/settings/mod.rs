pub mod ai_providers;

use laravel::prelude::*;

/// AI providers is the only Settings section so far; later tickets add the others.
pub async fn show() -> Redirect {
    redirect!(ai_providers::show)
}

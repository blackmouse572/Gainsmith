use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ShortcutKeys;
use crate::http::handlers::thread::shortcut_messages;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .post("/thread/messages", shortcut_messages::store)
        .middleware(Authenticate::via::<ShortcutKeys>())
        .middleware(Throttle::per_minute(20).bucket("shortcut"));

    route.fallback(async || laravel::abort(404));
}

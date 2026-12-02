use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{activity, context, progress, settings, thread};

pub fn routes(route: &mut Router) {
    route.get("/", thread::show);
    route.get("/progress", progress::show);
    route.get("/context", context::show);
    route.get("/activity", activity::index);
    route.get("/settings", settings::show);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

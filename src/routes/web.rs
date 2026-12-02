use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::onboarding::{body_stats, daily_target, pt_target, target_adjustment};
use crate::http::handlers::{activity, context, onboarding, progress, registration, session, settings, thread};
use crate::http::middleware::ensure_onboarded;

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", registration::create);
        route.post("/register", registration::store);
        route.get("/login", session::create);
        route.post("/login", session::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);

        route.get("/onboarding", onboarding::show);
        route.get("/onboarding/body", body_stats::edit);
        route.put("/onboarding/body", body_stats::update);
        route.get("/onboarding/daily-target", daily_target::show);
        route.post("/onboarding/daily-target", daily_target::store);
        route.get("/onboarding/daily-target/adjust", target_adjustment::create);
        route.post("/onboarding/daily-target/adjust", target_adjustment::store);
        route.get("/onboarding/daily-target/pt", pt_target::create);
        route.post("/onboarding/daily-target/pt", pt_target::store);

        route.middleware(ensure_onboarded).group(|route| {
            route.get("/", thread::show);
            route.get("/progress", progress::show);
            route.get("/context", context::show);
            route.get("/activity", activity::index);
            route.get("/settings", settings::show);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

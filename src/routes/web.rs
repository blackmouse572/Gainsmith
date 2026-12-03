use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::activity::undo;
use crate::http::handlers::ai_connection::{check, key, models};
use crate::http::handlers::onboarding::{
    ai_connection as onboarding_ai, body_stats, daily_target, pt_target, target_adjustment, training_plan,
    training_plan_confirmation,
};
use crate::http::handlers::settings::ai_providers;
use crate::http::handlers::thread::messages;
use crate::http::handlers::training_plans::{self, confirmation as plan_confirmation, planned_days};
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
        route.get("/onboarding/ai", onboarding_ai::edit);
        route.get("/onboarding/training-plan", training_plan::show);
        route.post("/onboarding/training-plan", training_plan::store);
        route.delete("/onboarding/training-plan", training_plan::destroy);
        route.post(
            "/onboarding/training-plan/confirmation",
            training_plan_confirmation::store,
        );
        route.put("/planned-days/{planned_day}", planned_days::update);
        route.get("/onboarding/daily-target", daily_target::show);
        route.post("/onboarding/daily-target", daily_target::store);
        route.get("/onboarding/daily-target/adjust", target_adjustment::create);
        route.post("/onboarding/daily-target/adjust", target_adjustment::store);
        route.get("/onboarding/daily-target/pt", pt_target::create);
        route.post("/onboarding/daily-target/pt", pt_target::store);

        route.put("/ai/key", key::update);
        route.delete("/ai/key", key::destroy);
        route.put("/ai/models", models::update);
        route.post("/ai/check", check::store);

        route.middleware(ensure_onboarded).group(|route| {
            route.get("/", thread::show);
            route.post("/thread/messages", messages::store);
            route.post("/activity/{activity}/undo", undo::store);
            route.post("/training-plans/{training_plan}/confirmation", plan_confirmation::store);
            route.delete("/training-plans/{training_plan}", training_plans::destroy);
            route.get("/progress", progress::show);
            route.get("/context", context::show);
            route.get("/activity", activity::index);
            route.get("/settings", settings::show);
            route.get("/settings/ai", ai_providers::show);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

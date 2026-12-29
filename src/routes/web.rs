use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::activity::{time as entry_time, undo};
use crate::http::handlers::ai_connection::{check, jev_key, key, models};
use crate::http::handlers::check_ins::confirmation;
use crate::http::handlers::exercises::merge;
use crate::http::handlers::onboarding::{
    ai_connection as onboarding_ai, body_stats, daily_target, food_preferences, pt_target, target_adjustment,
    training_plan, training_plan_confirmation,
};
use crate::http::handlers::settings::{
    account, ai_providers, export, meal_photos, preferences, quiet_hours, sessions, shortcut, target_suggestions,
    targets,
};
use crate::http::handlers::thread::{messages, photos, reactions, retries, stops};
use crate::http::handlers::training_plans::{self, confirmation as plan_confirmation, planned_days};
use crate::http::handlers::weekly_reviews::proposal;
use crate::http::handlers::{
    activity, check_ins, context, daily_target as edit_target, exercises, food_items, memories, onboarding, progress,
    registration, search, session, settings, suggested_meals, thread,
};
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
        route.get("/onboarding/food", food_preferences::edit);
        route.put("/onboarding/food", food_preferences::update);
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
        route.put("/ai/jev-key", jev_key::update);
        route.delete("/ai/jev-key", jev_key::destroy);

        route.delete("/settings/account", account::destroy);
        route.put("/settings/account", account::update);
        route.delete("/settings/devices/{device}", sessions::destroy);
        route.delete("/settings/devices", sessions::destroy_others);

        route.middleware(ensure_onboarded).group(|route| {
            route.get("/", thread::show);
            route.post("/thread/messages", messages::store);
            route.get("/messages/{message}/photo", photos::show);
            route.post("/messages/{message}/stop", stops::store);
            route.post("/messages/{message}/retry", retries::store);
            route.put("/messages/{message}/reaction", reactions::update);
            route.post("/activity/{activity}/undo", undo::store);
            route.put("/activity/{activity}/time", entry_time::update);
            route.post("/training-plans/{training_plan}/confirmation", plan_confirmation::store);
            route.delete("/training-plans/{training_plan}", training_plans::destroy);
            route.put("/food-items/{food_item}", food_items::update);
            route.post("/messages/{message}/suggested-meals", suggested_meals::store);
            route.get("/progress", progress::show);
            route.get("/exercises", exercises::index);
            route.put("/exercises/{exercise}", exercises::update);
            route.post("/exercises/{exercise}/merge", merge::store);
            route.get("/context", context::show);
            route.post("/memories", memories::store);
            route.put("/memories/{memory}", memories::update);
            route.delete("/memories/{memory}", memories::destroy);
            route.get("/activity", activity::index);
            route.get("/search", search::index);
            route.get("/settings", settings::show);
            route.get("/settings/preferences", preferences::show);
            route.put("/settings/preferences", preferences::update);
            route.get("/settings/ai", ai_providers::show);
            route.get("/settings/account", account::show);
            route.get("/settings/export", export::show);
            route.delete("/settings/meal-photos", meal_photos::destroy);
            route.get("/settings/shortcut", shortcut::show);
            route.post("/settings/shortcut", shortcut::store);
            route.delete("/settings/shortcut", shortcut::destroy);
            route.get("/settings/targets", targets::show);
            route.put("/settings/quiet-hours", quiet_hours::update);
            route.put("/settings/target-suggestions", target_suggestions::update);
            route.put("/daily-target", edit_target::update);
            route.put("/check-ins/{check_in}", check_ins::update);
            route.delete("/check-ins/{check_in}", check_ins::destroy);
            route.post("/check-ins/{check_in}/confirmation", confirmation::store);
            route.put("/weekly-reviews/{weekly_review}/proposal", proposal::update);
            route.delete("/weekly-reviews/{weekly_review}/proposal", proposal::destroy);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

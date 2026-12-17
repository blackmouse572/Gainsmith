use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::User;
use crate::today::Today;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let member: Option<User> = request.user().await?;
        let today = match &member {
            Some(member) => Some(Today::of(member).await?).filter(|today| today.kcal.target > 0),
            None => None,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            member => member,
            today => today,
            agentation => !laravel::config().app.env.is_production(),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

use laravel::auth::{Auth, Authenticated};
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;

use crate::http::handlers::session;
use crate::models::User;
use crate::photos;

#[laravel::input]
#[validate(authenticated)]
pub struct AccountDeletion {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn show() -> Page {
    head::merge(Head::new().title("Account and data"));

    inertia::render("settings/Account", props! {})
}

/// Deleting the Member cascades to every row they own; their sessions and photos go too.
pub async fn destroy(
    Authenticated(member): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    Valid(_): Valid<AccountDeletion>,
) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    db::table("sessions")
        .filter(col("user_id").eq(member.id))
        .delete()
        .await?;
    photos::forget_all(member.id).await?;
    member.delete().await?;

    Ok(redirect!(session::create))
}

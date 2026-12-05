use laravel::auth::{Auth, Authenticated};
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::session;
use crate::http::handlers::settings::sessions::Device;
use crate::models::{Meal, User};
use crate::photos;

#[laravel::input]
#[validate(authenticated)]
pub struct AccountChange {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AccountDeletion {
    #[validate(required, current_password)]
    password: Password,
}

/// Account and data: name and email, where the Member is signed in, export, meal photos and deleting the account.
pub async fn show(member: Authenticated<User>, session: Session) -> laravel::Result<Page> {
    head::merge(Head::new().title("Account and data"));

    let devices = Device::of(member.id, &session.id()).await?;
    let meal_photos = Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .filter(Meal::photo_path.is_not_null())
        .count()
        .await?;

    Ok(inertia::render("settings/Account", props! { devices, meal_photos }))
}

pub async fn update(member: Authenticated<User>, Valid(change): Valid<AccountChange>) -> laravel::Result<Redirect> {
    let mut member = User::find_or_fail(member.id).await?;
    update!(member {
        name: change.name.trim().to_owned(),
        email: change.email.trim().to_lowercase(),
    })
    .await?;

    Ok(Redirect::back().with("status", "Account saved."))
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

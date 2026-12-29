use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ShortcutKey, User};

/// iPhone Shortcut: the key that lets a Shortcut send to the Thread, and the steps to build it. A new key shows
/// once, right after it is made.
pub async fn show(member: Authenticated<User>, session: Session) -> laravel::Result<Page> {
    head::merge(Head::new().title("iPhone Shortcut"));

    let key = ShortcutKey::of(member.id).await?;
    let new_key: Option<String> = session.get("shortcut_key");

    Ok(inertia::render(
        "settings/Shortcut",
        props! { key_info => key, new_key },
    ))
}

pub async fn store(member: Authenticated<User>) -> laravel::Result<Redirect> {
    let key = ShortcutKey::issue(member.id).await?;

    Ok(redirect!(show).with("shortcut_key", key))
}

pub async fn destroy(member: Authenticated<User>) -> laravel::Result<Redirect> {
    ShortcutKey::revoke(member.id).await?;

    Ok(redirect!(show))
}

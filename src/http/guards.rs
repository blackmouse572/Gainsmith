use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{ShortcutKey, User};

/// Signs a Member's iPhone Shortcut in with the key from Settings.
#[singleton]
pub struct ShortcutKeys;

impl RequestGuard for ShortcutKeys {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(key) = request.bearer_token() else {
            return Ok(None);
        };
        let Some(mut key) = ShortcutKey::matching(key.trim()).await? else {
            return Ok(None);
        };
        update!(key {
            last_used_at: Some(laravel::now().timestamp())
        })
        .await?;

        User::find(key.user_id).await
    }
}

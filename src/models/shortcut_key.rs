use laravel::model::{create, model};
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::last4;

/// The key a Member's iPhone Shortcut posts to the Thread with. It works for sending messages
/// and nothing else, and only its hash is stored.
#[model(table = "shortcut_keys")]
pub struct ShortcutKey {
    pub id: i64,
    pub user_id: i64,
    #[serde(skip)]
    pub key_hash: String,
    pub key_last4: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ShortcutKey {
    pub async fn of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::user_id.eq(member_id)).await
    }

    /// Makes a new key, which stops the Member's old one. The key itself is returned only here.
    pub async fn issue(member_id: i64) -> laravel::Result<String> {
        Self::revoke(member_id).await?;

        let key = format!("gs_{}", str::random(40));
        create!(ShortcutKey {
            user_id: member_id,
            key_hash: hash_of(&key),
            key_last4: last4(&key),
        })
        .await?;

        Ok(key)
    }

    pub async fn revoke(member_id: i64) -> laravel::Result<()> {
        if let Some(key) = Self::of(member_id).await? {
            key.delete().await?;
        }

        Ok(())
    }

    pub async fn matching(key: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::key_hash.eq(hash_of(key))).await
    }
}

fn hash_of(key: &str) -> String {
    hex::encode(Sha256::digest(key))
}

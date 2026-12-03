use laravel::auth::{Access, policy};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// Where the Member stated a Memory: in an Onboarding step, in the Thread, or by adding it on the Context page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MemorySource {
    Onboarding,
    Thread,
    Context,
}

/// A lasting fact the Member stated, such as a dislike, an allergy or a PT instruction. Never a guess.
#[model(table = "memories")]
pub struct Memory {
    pub id: i64,
    pub user_id: i64,
    pub text: String,
    pub source: MemorySource,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Memory {
    /// The longest a Memory may be, in characters.
    pub const LONGEST: usize = 140;

    /// The Member's Memories, newest first.
    pub async fn of(member_id: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::id.desc())
            .get()
            .await
    }

    pub async fn from_onboarding(member_id: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::source.eq(MemorySource::Onboarding))
            .order_by(Self::id.asc())
            .get()
            .await
    }
}

pub struct MemoryPolicy;

#[policy]
impl MemoryPolicy {
    pub fn update(member: &User, memory: &Memory) -> Access {
        Self::owns(member, memory)
    }

    pub fn delete(member: &User, memory: &Memory) -> Access {
        Self::owns(member, memory)
    }
}

impl MemoryPolicy {
    /// Another Member's Memory answers as missing, so its id gives nothing away.
    fn owns(member: &User, memory: &Memory) -> Access {
        if member.id == memory.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Memory)]
pub struct MemoryFactory;

impl MemoryFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Memory> {
        create!(Memory {
            text: "Doesn't eat beef",
            source: MemorySource::Thread,
            ..
        })
    }
}

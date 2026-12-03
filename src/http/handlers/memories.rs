use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Memory, MemoryPolicy, MemorySource, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreMemory {
    #[validate(required, max_length(140).message("Keep a Memory under 140 characters."))]
    text: String,
}

#[laravel::input]
#[validate(authorize(MemoryPolicy::update, route("memory")))]
pub struct UpdateMemory {
    #[validate(required, max_length(140).message("Keep a Memory under 140 characters."))]
    text: String,
}

/// A Memory the Member adds by hand on the Context page.
pub async fn store(member: Authenticated<User>, Valid(form): Valid<StoreMemory>) -> laravel::Result<Redirect> {
    create!(Memory {
        user_id: member.id,
        text: form.text.trim().to_owned(),
        source: MemorySource::Context,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update(mut memory: Memory, Valid(form): Valid<UpdateMemory>) -> laravel::Result<Redirect> {
    update!(memory {
        text: form.text.trim().to_owned()
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(member: Authenticated<User>, memory: Memory) -> laravel::Result<Redirect> {
    member.authorize(MemoryPolicy::delete, &memory).await?;
    memory.delete().await?;

    Ok(Redirect::back())
}

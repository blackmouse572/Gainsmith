use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Exercise, Memory, User};

const MOST_RESULTS: u64 = 5;

#[laravel::query]
pub struct SearchQuery {
    #[default]
    #[validate(max_length(100))]
    q: String,
}

/// The sidebar's Search: the Member's own Exercises and Memories that match, for the command palette.
pub async fn index(member: Authenticated<User>, Query(search): Query<SearchQuery>) -> laravel::Result<Json<Found>> {
    let q = search.q.trim();
    if q.is_empty() {
        return Ok(Json(Found::default()));
    }

    let exercises = Exercise::query()
        .filter(Exercise::user_id.eq(member.id))
        .filter(Exercise::name.contains(q))
        .order_by(Exercise::name.asc())
        .limit(MOST_RESULTS)
        .get()
        .await?
        .into_iter()
        .map(|exercise| Hit {
            id: exercise.id,
            text: exercise.name,
        })
        .collect();
    let memories = Memory::query()
        .filter(Memory::user_id.eq(member.id))
        .filter(Memory::text.contains(q))
        .order_by(Memory::id.desc())
        .limit(MOST_RESULTS)
        .get()
        .await?
        .into_iter()
        .map(|memory| Hit {
            id: memory.id,
            text: memory.text,
        })
        .collect();

    Ok(Json(Found { exercises, memories }))
}

#[derive(Default, Serialize)]
pub struct Found {
    exercises: Vec<Hit>,
    memories: Vec<Hit>,
}

#[derive(Serialize)]
struct Hit {
    id: i64,
    text: String,
}

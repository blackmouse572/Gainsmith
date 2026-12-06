use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Appearance, CheckIn, Language, Memory, Units, User, WeekStart};

/// The Memories shown under Preferences; the rest are on Context.
const MEMORIES_SHOWN: usize = 3;

#[laravel::input]
#[validate(authenticated)]
pub struct PreferencesForm {
    #[validate(required)]
    pub units: Units,
    #[validate(required)]
    pub language: Language,
    #[validate(required)]
    pub appearance: Appearance,
    #[validate(required)]
    pub week_starts: WeekStart,
    #[serde(default)]
    pub reads_photos: bool,
    #[serde(default)]
    pub asks_when_unsure: bool,
    #[serde(default)]
    pub suggests_meals: bool,
    #[serde(default)]
    pub remembers: bool,
    #[serde(default)]
    pub edits_plan_from_chat: bool,
    #[serde(default)]
    pub uses_instructions: bool,
    #[serde(default)]
    pub converses: bool,
    #[validate(max_length(1500).message("Keep it under 1,500 characters."))]
    pub about_me: Option<String>,
    #[validate(max_length(1500).message("Keep it under 1,500 characters."))]
    pub coach_style: Option<String>,
}

/// Settings, Preferences: units, language, appearance and week start, what the coach may do on its own, the
/// Member's coaching instructions, and the newest Memories.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Preferences"));

    let all = Memory::of(member.id).await?;
    let more_memories = all.len().saturating_sub(MEMORIES_SHOWN);
    let memories: Vec<ShownMemory> = all.into_iter().take(MEMORIES_SHOWN).map(ShownMemory::from).collect();
    let preferences = Preferences::of(&member);

    Ok(inertia::render(
        "settings/Preferences",
        props! { preferences, memories, more_memories },
    ))
}

pub async fn update(member: Authenticated<User>, Valid(form): Valid<PreferencesForm>) -> laravel::Result<Redirect> {
    let mut member = User::find_or_fail(member.id).await?;
    let week_moved = member.week_starts != form.week_starts;
    update!(member {
        units: form.units,
        language: form.language,
        appearance: form.appearance,
        week_starts: form.week_starts,
        reads_photos: form.reads_photos,
        asks_when_unsure: form.asks_when_unsure,
        suggests_meals: form.suggests_meals,
        remembers: form.remembers,
        edits_plan_from_chat: form.edits_plan_from_chat,
        uses_instructions: form.uses_instructions,
        converses: form.converses,
        about_me: form.about_me.unwrap_or_default().trim().to_owned(),
        coach_style: form.coach_style.unwrap_or_default().trim().to_owned(),
    })
    .await?;
    if week_moved {
        CheckIn::follow_week_start(&member).await?;
    }

    Ok(Redirect::back())
}

#[derive(Serialize)]
struct Preferences {
    units: Units,
    language: Language,
    appearance: Appearance,
    week_starts: WeekStart,
    reads_photos: bool,
    asks_when_unsure: bool,
    suggests_meals: bool,
    remembers: bool,
    edits_plan_from_chat: bool,
    uses_instructions: bool,
    converses: bool,
    about_me: String,
    coach_style: String,
}

impl Preferences {
    fn of(member: &User) -> Self {
        Self {
            units: member.units,
            language: member.language,
            appearance: member.appearance,
            week_starts: member.week_starts,
            reads_photos: member.reads_photos,
            asks_when_unsure: member.asks_when_unsure,
            suggests_meals: member.suggests_meals,
            remembers: member.remembers,
            edits_plan_from_chat: member.edits_plan_from_chat,
            uses_instructions: member.uses_instructions,
            converses: member.converses,
            about_me: member.about_me.clone(),
            coach_style: member.coach_style.clone(),
        }
    }
}

#[derive(Serialize)]
struct ShownMemory {
    id: i64,
    text: String,
    saved_on: String,
}

impl From<Memory> for ShownMemory {
    fn from(memory: Memory) -> Self {
        Self {
            id: memory.id,
            text: memory.text,
            saved_on: memory.created_at.strftime("%-d %b").to_string(),
        }
    }
}

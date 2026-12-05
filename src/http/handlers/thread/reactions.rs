use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Author, Message, User};

/// The emoji a Member can react with. The composer shows the same set.
pub const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "💪", "🔥", "🙏"];

#[laravel::input]
#[validate(authenticated)]
pub struct Reaction {
    /// Empty takes the reaction off.
    pub emoji: Option<String>,
}

/// The Member reacts to an agent message with one emoji, replacing any earlier one. The agent reacts to theirs.
pub async fn update(
    member: Authenticated<User>,
    mut message: Message,
    Valid(form): Valid<Reaction>,
) -> laravel::Result<Redirect> {
    if message.user_id != member.id || message.author != Author::Agent {
        laravel::abort!(404);
    }
    let reaction = form.emoji.filter(|emoji| !emoji.is_empty());
    if reaction.as_deref().is_some_and(|emoji| !REACTIONS.contains(&emoji)) {
        invalid!(emoji => "Pick one of the reactions.");
    }

    update!(message { reaction }).await?;

    Ok(Redirect::back())
}

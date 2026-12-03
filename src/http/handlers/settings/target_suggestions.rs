use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct TargetSuggestions {
    #[serde(default)]
    pub enabled: bool,
}

/// "Suggest a new target each Sunday": whether the Weekly Review may propose a Daily Target change.
pub async fn update(
    member: Authenticated<User>,
    Valid(suggestions): Valid<TargetSuggestions>,
) -> laravel::Result<Redirect> {
    let mut member = User::find_or_fail(member.id).await?;
    update!(member {
        suggests_targets: suggestions.enabled
    })
    .await?;

    Ok(Redirect::back())
}

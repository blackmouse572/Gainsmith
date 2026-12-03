use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{DailyTarget, TargetSource, User};

#[laravel::input]
#[validate(authenticated)]
pub struct EditTarget {
    #[validate(required, between(1200, 6000).message("Enter 1,200 to 6,000 kcal."))]
    pub calories: i64,
    #[validate(required, between(30, 400).message("Enter 30 to 400 g."))]
    pub protein_g: i64,
    /// "These are my PT's numbers".
    #[serde(default)]
    pub from_pt: bool,
}

/// The Member edits their Daily Target in Settings or on the Context page. It shows in Activity, with Undo.
pub async fn update(member: Authenticated<User>, Valid(edit): Valid<EditTarget>) -> laravel::Result<Redirect> {
    let source = if edit.from_pt {
        TargetSource::Pt
    } else {
        TargetSource::Adjusted
    };
    DailyTarget::edit(member.id, None, edit.calories, edit.protein_g, source).await?;

    Ok(Redirect::back())
}

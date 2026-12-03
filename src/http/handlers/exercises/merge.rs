use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Exercise, ExerciseAlias, User, WorkoutSet};

#[laravel::input]
#[validate(authenticated)]
pub struct MergeExercise {
    /// The Exercise that stays.
    #[validate(required, label = "Exercise")]
    into: i64,
}

/// Merges the Exercise into another: every set and alias moves to the survivor, so all history stays together.
pub async fn store(
    member: Authenticated<User>,
    exercise: Exercise,
    Valid(form): Valid<MergeExercise>,
) -> laravel::Result<Redirect> {
    if exercise.user_id != member.id {
        laravel::abort!(404);
    }
    let survivor = Exercise::find(form.into)
        .await?
        .filter(|survivor| survivor.user_id == member.id);
    let Some(survivor) = survivor.filter(|survivor| survivor.id != exercise.id) else {
        invalid!(into => "Pick another of your Exercises.");
    };

    laravel::db::transaction(async |_tx| {
        WorkoutSet::query()
            .filter(WorkoutSet::exercise_id.eq(exercise.id))
            .update()
            .exercise_id(survivor.id)
            .await?;
        ExerciseAlias::query()
            .filter(ExerciseAlias::exercise_id.eq(exercise.id))
            .update()
            .exercise_id(survivor.id)
            .await?;
        exercise.delete().await?;

        Ok(())
    })
    .await?;

    Ok(Redirect::back())
}

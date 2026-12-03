use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Activity, DailyTarget, Meal, Subject, User, WeighIn, Workout};

/// Undo on a Card: removes the Entry (a Meal takes its Food Items with it), or the Daily Target a Weekly Review
/// applied, and keeps the Activity item, marked undone.
pub async fn store(member: Authenticated<User>, mut activity: Activity) -> laravel::Result<Redirect> {
    if activity.user_id != member.id {
        laravel::abort!(404);
    }
    if activity.is_undone() {
        return Ok(Redirect::back());
    }

    laravel::db::transaction(async |_tx| {
        match activity.subject_type {
            Subject::WeighIn => {
                WeighIn::query()
                    .filter(WeighIn::id.eq(activity.subject_id))
                    .filter(WeighIn::user_id.eq(member.id))
                    .delete()
                    .await?;
            }
            Subject::Workout => {
                Workout::query()
                    .filter(Workout::id.eq(activity.subject_id))
                    .filter(Workout::user_id.eq(member.id))
                    .delete()
                    .await?;
            }
            Subject::Meal => {
                Meal::query()
                    .filter(Meal::id.eq(activity.subject_id))
                    .filter(Meal::user_id.eq(member.id))
                    .delete()
                    .await?;
            }
            Subject::DailyTarget => {
                DailyTarget::query()
                    .filter(DailyTarget::id.eq(activity.subject_id))
                    .filter(DailyTarget::user_id.eq(member.id))
                    .delete()
                    .await?;
            }
        }
        update!(activity {
            undone_at: Some(laravel::now().timestamp())
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(Redirect::back())
}

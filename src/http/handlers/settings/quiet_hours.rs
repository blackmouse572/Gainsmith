use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct QuietHours {
    #[validate(required, date_format("%H:%M"), label = "start")]
    pub quiet_from: String,
    #[validate(required, date_format("%H:%M"), label = "end")]
    pub quiet_until: String,
}

pub async fn update(member: Authenticated<User>, Valid(hours): Valid<QuietHours>) -> laravel::Result<Redirect> {
    let mut member = User::find_or_fail(member.id).await?;
    let quiet_from = civil::Time::strptime("%H:%M", &hours.quiet_from)?;
    let quiet_until = civil::Time::strptime("%H:%M", &hours.quiet_until)?;
    update!(member {
        quiet_from,
        quiet_until
    })
    .await?;

    Ok(Redirect::back())
}

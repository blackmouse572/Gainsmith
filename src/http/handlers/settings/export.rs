use laravel::auth::Authenticated;
use laravel::http::Download;

use crate::export;
use crate::models::User;

/// "Export my data": a zip of CSVs and meal photos.
pub async fn show(member: Authenticated<User>) -> laravel::Result<Download> {
    let day = laravel::now().timestamp().in_tz(&member.time_zone)?.date();

    Ok(Download::new(
        format!("gainsmith-{day}.zip"),
        export::zip_for(&member).await?,
    ))
}

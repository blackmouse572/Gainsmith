use app::models::{AiConnection, BodyStats, DailyTarget, TargetSource, User, WeighIn};
use laravel::model::create;

/// A Member who has finished Onboarding, so the Thread and the rest of the app are unlocked.
pub async fn onboarded_member() -> laravel::Result<User> {
    let member = User::factory().create().await?;

    create!(BodyStats::factory() { user_id: member.id }).await?;
    create!(WeighIn {
        user_id: member.id,
        weight_kg: 58.5,
        weighed_at: laravel::now().timestamp(),
    })
    .await?;
    create!(AiConnection::factory() { user_id: member.id }).await?;
    create!(DailyTarget {
        user_id: member.id,
        calories: 2800,
        protein_g: 110,
        source: TargetSource::Calculated,
    })
    .await?;

    Ok(member)
}

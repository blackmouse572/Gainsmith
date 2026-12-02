use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WeighIn {
    pub id: i64,
    pub user_id: i64,
    pub weight_kg: f64,
    pub weighed_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WeighIn {
    pub async fn latest_of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::weighed_at.desc())
            .order_by(Self::id.desc())
            .first()
            .await
    }
}

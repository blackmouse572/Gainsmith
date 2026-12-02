use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Sex as the calorie maths needs it. `Unspecified` uses the midpoint of the two formulas.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Male,
    Female,
    Unspecified,
}

#[model(table = "body_stats")]
pub struct BodyStats {
    pub id: i64,
    pub user_id: i64,
    pub sex: Sex,
    pub age: i64,
    pub height_cm: f64,
    pub goal_weight_kg: f64,
    pub training_days: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl BodyStats {
    pub async fn of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::user_id.eq(member_id)).await
    }
}

#[factory(BodyStats)]
pub struct BodyStatsFactory;

impl BodyStatsFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<BodyStats> {
        create!(BodyStats {
            sex: Sex::Male,
            age: 24,
            height_cm: 172.0,
            goal_weight_kg: 65.0,
            training_days: 4,
            ..
        })
    }
}

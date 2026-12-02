use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{BodyStats, Sex};

/// Where a Daily Target came from. A PT's numbers take precedence over the others.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TargetSource {
    Calculated,
    Adjusted,
    Pt,
}

/// Every Daily Target a Member has had; the current one is chosen by [`DailyTarget::current`].
#[model]
pub struct DailyTarget {
    pub id: i64,
    pub user_id: i64,
    pub calories: i64,
    pub protein_g: i64,
    pub source: TargetSource,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DailyTarget {
    /// The PT's latest numbers if there are any, otherwise the latest target.
    pub async fn current(member_id: i64) -> laravel::Result<Option<Self>> {
        let newest_first = || {
            Self::query()
                .filter(Self::user_id.eq(member_id))
                .order_by(Self::id.desc())
        };

        if let Some(pt) = newest_first().filter(Self::source.eq(TargetSource::Pt)).first().await? {
            return Ok(Some(pt));
        }

        newest_first().first().await
    }
}

/// Kilocalories in a kilogram of gained body weight, the usual rule of thumb.
const KCAL_PER_KG: f64 = 7700.0;
const SURPLUS_KCAL: i64 = 400;
const PROTEIN_G_PER_KG: f64 = 1.9;

/// The calculated Daily Target and the numbers behind it, shown to the Member before they accept it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Estimate {
    pub maintenance_kcal: i64,
    pub surplus_kcal: i64,
    pub calories: i64,
    pub protein_g: i64,
    pub protein_g_per_kg: f64,
}

impl Estimate {
    /// Mifflin-St Jeor resting energy, times an activity factor from training days, plus a 400 kcal surplus.
    /// Protein is 1.9 g per kg. Calories round to 50 and protein to 5, so the numbers read as targets.
    pub fn for_member(stats: &BodyStats, weight_kg: f64) -> Self {
        Self::calculate(stats.sex, stats.age, stats.height_cm, stats.training_days, weight_kg)
    }

    pub fn calculate(sex: Sex, age: i64, height_cm: f64, training_days: i64, weight_kg: f64) -> Self {
        let sex_constant = match sex {
            Sex::Male => 5.0,
            Sex::Female => -161.0,
            Sex::Unspecified => -78.0,
        };
        let resting = 10.0 * weight_kg + 6.25 * height_cm - 5.0 * age as f64 + sex_constant;
        let activity = match training_days {
            ..=0 => 1.2,
            1..=2 => 1.375,
            3..=5 => 1.55,
            _ => 1.725,
        };
        let maintenance_kcal = round_to(resting * activity, 50);

        Self {
            maintenance_kcal,
            surplus_kcal: SURPLUS_KCAL,
            calories: maintenance_kcal + SURPLUS_KCAL,
            protein_g: round_to(PROTEIN_G_PER_KG * weight_kg, 5),
            protein_g_per_kg: PROTEIN_G_PER_KG,
        }
    }

    /// Expected weight gain in kg a week when eating `calories` a day.
    pub fn weekly_gain_kg(&self, calories: i64) -> f64 {
        (calories - self.maintenance_kcal) as f64 * 7.0 / KCAL_PER_KG
    }
}

fn round_to(value: f64, step: i64) -> i64 {
    (value / step as f64).round() as i64 * step
}

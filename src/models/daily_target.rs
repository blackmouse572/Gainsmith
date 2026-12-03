use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Action, Activity, BodyStats, Sex, Subject, WeeklyReview, WeighIn};
use crate::today::thousands;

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
    /// The newest target: the Member's or their PT's numbers, whichever they set last. Onboarding and the Weekly
    /// Review never replace the PT's numbers on their own.
    pub async fn current(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// The Member's edit, from Settings, the Context page or the Thread (`message_id`). It adds a new target
    /// rather than changing the old one, so Undo brings the old one back and earlier Days keep the target they had.
    /// `source` is `Pt` for the PT's numbers and `Adjusted` for the Member's own. Nothing is recorded when nothing
    /// changed.
    pub async fn edit(
        member_id: i64,
        message_id: Option<i64>,
        calories: i64,
        protein_g: i64,
        source: TargetSource,
    ) -> laravel::Result<Option<Activity>> {
        let current = Self::current(member_id).await?;
        let unchanged = current.as_ref().is_some_and(|current| {
            (current.calories, current.protein_g) == (calories, protein_g)
                && (current.source == source
                    || (source == TargetSource::Adjusted && current.source != TargetSource::Pt))
        });
        if unchanged {
            return Ok(None);
        }

        let summary = edit_summary(current.as_ref(), calories, protein_g, source);
        laravel::db::transaction(async |_tx| {
            let target = create!(DailyTarget {
                user_id: member_id,
                calories,
                protein_g,
                source,
            })
            .await?;
            create!(Activity {
                user_id: member_id,
                message_id,
                subject_type: Subject::DailyTarget,
                subject_id: target.id,
                action: Action::Changed,
                summary,
                undone_at: None::<Timestamp>,
            })
            .await
            .map(Some)
        })
        .await
    }

    /// The change that made this the Daily Target, while Undo can still take it back.
    pub async fn undoable_change(&self) -> laravel::Result<Option<Activity>> {
        Activity::query()
            .filter(Activity::user_id.eq(self.user_id))
            .filter(Activity::subject_type.eq(Subject::DailyTarget))
            .filter(Activity::subject_id.eq(self.id))
            .filter(Activity::undone_at.is_null())
            .first()
            .await
    }
}

/// "Daily Target 2,800 → 3,000 kcal, 110 → 130 g protein", naming only what changed.
fn edit_summary(before: Option<&DailyTarget>, calories: i64, protein_g: i64, source: TargetSource) -> String {
    let Some(before) = before else {
        return format!(
            "Daily Target set to {} kcal, {protein_g} g protein",
            thousands(calories)
        );
    };

    let mut changes = Vec::new();
    if before.calories != calories {
        changes.push(format!("{} → {} kcal", thousands(before.calories), thousands(calories)));
    }
    if before.protein_g != protein_g {
        changes.push(format!("{} → {protein_g} g protein", before.protein_g));
    }
    let note = match (before.source == TargetSource::Pt, source == TargetSource::Pt) {
        (false, true) => Some("your PT's numbers"),
        (true, false) => Some("your own numbers"),
        _ => None,
    };
    match (changes.is_empty(), note) {
        (true, Some(note)) => format!("Daily Target marked as {note}"),
        (false, Some(note)) => format!("Daily Target {}, {note}", changes.join(", ")),
        _ => format!("Daily Target {}", changes.join(", ")),
    }
}

/// The current Daily Target as Settings and the Context page show it, with where it came from and the change
/// Undo would take back.
#[derive(Clone, Debug, Serialize)]
pub struct ShownTarget {
    pub calories: i64,
    pub protein_g: i64,
    pub source: TargetSource,
    pub created_at: Timestamp,
    pub from_weekly_review: bool,
    pub undo_activity_id: Option<i64>,
    /// The latest Weigh-in, so protein reads as grams per kg.
    pub weight_kg: Option<f64>,
}

impl ShownTarget {
    pub async fn of(member_id: i64) -> laravel::Result<Option<Self>> {
        let Some(target) = DailyTarget::current(member_id).await? else {
            return Ok(None);
        };
        let change = target.undoable_change().await?;

        Ok(Some(Self {
            calories: target.calories,
            protein_g: target.protein_g,
            source: target.source,
            created_at: target.created_at,
            from_weekly_review: match &change {
                Some(change) => {
                    WeeklyReview::query()
                        .filter(WeeklyReview::activity_id.eq(change.id))
                        .exists()
                        .await?
                }
                None => false,
            },
            undo_activity_id: change.map(|change| change.id),
            weight_kg: WeighIn::latest_of(member_id).await?.map(|weigh_in| weigh_in.weight_kg),
        }))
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

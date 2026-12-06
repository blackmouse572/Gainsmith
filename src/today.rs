//! Where a Member stands on a Day: calories and protein eaten against the Daily Target.

use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::day;
use crate::models::{DailyTarget, FoodItem, Meal, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub eaten: i64,
    pub target: i64,
}

impl Progress {
    pub fn left(self) -> i64 {
        (self.target - self.eaten).max(0)
    }
}

/// How far eating lags behind an even spread of the Daily Target from 7:00 to 21:00.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    pub kcal_behind: i64,
    pub protein_behind: i64,
}

impl Pace {
    /// Small lags are normal between meals; only a real gap is worth a nudge.
    const KCAL_SLACK: i64 = 250;
    pub const PROTEIN_SLACK: i64 = 20;

    pub fn is_behind(self) -> bool {
        self.kcal_behind >= Self::KCAL_SLACK || self.protein_behind >= Self::PROTEIN_SLACK
    }
}

const EATING_STARTS_MINUTE: i64 = 7 * 60;
const EATING_ENDS_MINUTE: i64 = 21 * 60;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Today {
    pub day: civil::Date,
    pub kcal: Progress,
    pub protein: Progress,
}

impl Today {
    /// The Member's current Day.
    pub async fn of(member: &User) -> laravel::Result<Self> {
        Self::on(member, day::of(laravel::now().timestamp(), &member.time_zone)?).await
    }

    pub async fn on(member: &User, day: civil::Date) -> laravel::Result<Self> {
        let target = DailyTarget::current(member.id).await?;
        let (calories, protein_g) = eaten_on(member.id, day).await?;

        Ok(Self {
            day,
            kcal: Progress {
                eaten: calories,
                target: target.as_ref().map_or(0, |target| target.calories),
            },
            protein: Progress {
                eaten: protein_g.round() as i64,
                target: target.as_ref().map_or(0, |target| target.protein_g),
            },
        })
    }

    /// How far behind pace the Member is at `at`, a moment in this Day.
    pub fn pace_at(&self, at: Timestamp, time_zone: &str) -> laravel::Result<Pace> {
        let local = at.in_tz(time_zone)?;
        let mut minute = i64::from(local.hour()) * 60 + i64::from(local.minute());
        // Midnight to 4 AM still belongs to the Day that started the evening before...
        if minute < 4 * 60 {
            minute += 24 * 60;
        }
        let share = ((minute - EATING_STARTS_MINUTE) as f64 / (EATING_ENDS_MINUTE - EATING_STARTS_MINUTE) as f64)
            .clamp(0.0, 1.0);
        let behind = |progress: Progress| ((progress.target as f64 * share).round() as i64 - progress.eaten).max(0);

        Ok(Pace {
            kcal_behind: behind(self.kcal),
            protein_behind: behind(self.protein),
        })
    }

    pub fn is_done(&self) -> bool {
        self.kcal.left() == 0 && self.protein.left() == 0
    }

    /// "640 kcal and 32 g protein to go." or that the Daily Target is reached.
    pub fn summary(&self) -> String {
        match (self.kcal.left(), self.protein.left()) {
            (0, 0) => "Daily Target reached for calories and protein.".into(),
            (0, protein) => format!("Calories done for today; {protein} g protein to go."),
            (kcal, 0) => format!("{} kcal to go, and protein is done.", thousands(kcal)),
            (kcal, protein) => format!("{} kcal and {protein} g protein to go.", thousands(kcal)),
        }
    }
}

async fn eaten_on(member_id: i64, day: civil::Date) -> laravel::Result<(i64, f64)> {
    let meal_ids: Vec<i64> = Meal::query()
        .filter(Meal::user_id.eq(member_id))
        .filter(Meal::day.eq(day))
        .get()
        .await?
        .into_iter()
        .map(|meal| meal.id)
        .collect();
    if meal_ids.is_empty() {
        return Ok((0, 0.0));
    }

    let items = FoodItem::query()
        .filter(FoodItem::meal_id.is_in(meal_ids))
        .get()
        .await?;

    Ok((
        items.iter().map(|item| item.calories).sum(),
        items.iter().map(|item| item.protein_g).sum(),
    ))
}

/// 323 → 320, for numbers that are estimates anyway.
pub fn round_to_ten(value: i64) -> i64 {
    (value + 5).div_euclid(10) * 10
}

/// 1290 → "1,290".
pub fn thousands(value: i64) -> String {
    let digits = value.abs().to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }

    if value < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today(kcal: i64, protein: i64) -> Today {
        Today {
            day: civil::date(2026, 12, 3),
            kcal: Progress {
                eaten: kcal,
                target: 2800,
            },
            protein: Progress {
                eaten: protein,
                target: 110,
            },
        }
    }

    #[test]
    fn pace_spreads_the_target_from_seven_to_nine() {
        // 15:00 in Ho Chi Minh City is 08:00 UTC: 8 of 14 hours in, so 1,600 kcal and 63 g are on pace.
        let three_pm: Timestamp = "2026-12-03T08:00:00Z".parse().unwrap();
        let hcm = "Asia/Ho_Chi_Minh";

        let pace = today(1290, 60).pace_at(three_pm, hcm).unwrap();
        assert_eq!(pace.kcal_behind, 310);
        assert_eq!(pace.protein_behind, 3);
        assert!(pace.is_behind());

        assert!(!today(1500, 60).pace_at(three_pm, hcm).unwrap().is_behind());
        let early: Timestamp = "2026-12-02T23:30:00Z".parse().unwrap();
        assert_eq!(today(0, 0).pace_at(early, hcm).unwrap(), Pace::default());
    }

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(760), "760");
        assert_eq!(thousands(1290), "1,290");
        assert_eq!(thousands(12850), "12,850");
    }
}

//! Where a Member stands on a Day: calories and protein eaten against the Daily Target.

use laravel::time::civil;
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

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(760), "760");
        assert_eq!(thousands(1290), "1,290");
        assert_eq!(thousands(12850), "12,850");
    }
}

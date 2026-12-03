use laravel::model::model;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

/// Something the Member ate, made of Food Items. `day` is the Member's Day it counts for (4:00 AM rollover).
#[model]
pub struct Meal {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    pub slot: Slot,
    pub eaten_at: Timestamp,
    pub day: civil::Date,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Meal {
    pub async fn items(&self) -> laravel::Result<Vec<FoodItem>> {
        FoodItem::query()
            .filter(FoodItem::meal_id.eq(self.id))
            .order_by(FoodItem::id.asc())
            .get()
            .await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Breakfast,
    Lunch,
    Dinner,
    Snack,
}

impl Slot {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "breakfast" => Some(Slot::Breakfast),
            "lunch" => Some(Slot::Lunch),
            "dinner" => Some(Slot::Dinner),
            "snack" => Some(Slot::Snack),
            _ => None,
        }
    }

    /// The likely slot at a local time of day, when the Member didn't say.
    pub fn at(hour: i8, minute: i8) -> Self {
        match (hour, minute) {
            (4..=9, _) | (10, 0..=29) => Slot::Breakfast,
            (10..=14, _) => Slot::Lunch,
            (18..=21, _) => Slot::Dinner,
            _ => Slot::Snack,
        }
    }
}

/// One food in a Meal, with the amount the Member had and what it adds to the Day.
#[model(table = "food_items")]
pub struct FoodItem {
    pub id: i64,
    pub meal_id: i64,
    pub name: String,
    pub amount: String,
    pub calories: i64,
    pub protein_g: f64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

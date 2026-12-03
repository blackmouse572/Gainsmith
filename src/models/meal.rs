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
    /// The plate photo the Meal was read from, on the private disk. The Member's message points at the same file.
    pub photo_path: Option<String>,
    /// The one short question asked when the main model was unsure about portions.
    pub follow_up: Option<String>,
    /// Set by the Member's next message, whether it answered the question or moved on.
    pub follow_up_closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Meal {
    /// Where the Thread loads the Meal's photo from: the Member message that carried it.
    pub fn photo_url(&self) -> Option<String> {
        self.photo_path.as_ref()?;
        self.message_id.map(|id| format!("/messages/{id}/photo"))
    }

    /// Some Food Item is still a best guess.
    pub fn is_low_confidence(items: &[FoodItem]) -> bool {
        items.iter().any(|item| item.low_confidence)
    }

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
    /// A best guess the Member hasn't confirmed, such as a portion read from a photo.
    #[default]
    pub low_confidence: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

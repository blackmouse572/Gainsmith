use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// One write the agent made, linked to the message that caused it, so the Member can see and undo it.
#[model(table = "activities")]
pub struct Activity {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    pub subject_type: Subject,
    pub subject_id: i64,
    pub summary: String,
    pub undone_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Activity {
    pub fn is_undone(&self) -> bool {
        self.undone_at.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    WeighIn,
    Meal,
    Workout,
    DailyTarget,
}

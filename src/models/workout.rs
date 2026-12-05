use laravel::model::model;
use laravel::time::Timestamp;

/// Exercise sets logged together, with an optional note and an optional Planned Day.
#[model]
pub struct Workout {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    pub note: Option<String>,
    pub planned_day_id: Option<i64>,
    pub performed_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One set of an Exercise: weight × reps. No weight means a bodyweight set. No reps means the Member named the
/// Exercise but hasn't said its sets yet: the row only keeps the Exercise on the Workout.
#[model]
pub struct WorkoutSet {
    pub id: i64,
    pub workout_id: i64,
    pub exercise_id: i64,
    pub position: i64,
    pub weight_kg: Option<f64>,
    pub reps: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

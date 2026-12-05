use laravel::db::{self, Json, col, values};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::models::{DailyTarget, FoodItem, Meal, Memory, Slot, WeighIn, Workout, WorkoutSet};

/// One change the app made, linked to the message that caused it, so the Member can see and undo it.
#[model(table = "activities")]
pub struct Activity {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    pub subject_type: Subject,
    pub subject_id: i64,
    #[default]
    pub action: Action,
    pub summary: String,
    /// The Entry as it was before a change or removal, so Undo can put it back exactly.
    pub before: Option<Json<Snapshot>>,
    pub undone_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    WeighIn,
    Meal,
    Workout,
    Memory,
    DailyTarget,
}

/// What the change did to its subject.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Added,
    Changed,
    Removed,
}

impl Activity {
    pub fn is_undone(&self) -> bool {
        self.undone_at.is_some()
    }

    /// Records a correction to an Entry, keeping the Entry as it was before.
    pub async fn record_change(
        member_id: i64,
        message_id: impl Into<Option<i64>>,
        action: Action,
        before: Snapshot,
        subject_id: i64,
        summary: String,
    ) -> laravel::Result<Self> {
        let subject_type = before.subject();
        let before = Some(Json(before));
        let message_id = message_id.into();

        create!(Activity {
            user_id: member_id,
            message_id,
            subject_type,
            subject_id,
            action,
            summary,
            before,
        })
        .await
    }

    /// Puts things back as they were before this change: a change or removal restores the Entry,
    /// anything added is removed again. The item stays, marked undone.
    pub async fn undo(mut self) -> laravel::Result<()> {
        if self.is_undone() {
            return Ok(());
        }

        db::transaction(async |_tx| {
            match &self.before {
                Some(Json(before)) => before.restore(self.user_id, self.subject_id).await?,
                None => self.remove_subject().await?,
            }
            update!(self {
                undone_at: Some(laravel::now().timestamp())
            })
            .await?;

            Ok(())
        })
        .await
    }

    async fn remove_subject(&self) -> laravel::Result<()> {
        let (id, member) = (self.subject_id, self.user_id);
        match self.subject_type {
            Subject::WeighIn => {
                WeighIn::query()
                    .filter(WeighIn::id.eq(id))
                    .filter(WeighIn::user_id.eq(member))
                    .delete()
                    .await?;
            }
            Subject::Meal => {
                let meal = Meal::query()
                    .filter(Meal::id.eq(id))
                    .filter(Meal::user_id.eq(member))
                    .first()
                    .await?;
                if let Some(meal) = meal {
                    if let Some(path) = &meal.photo_path {
                        crate::photos::forget(member, path).await?;
                    }
                    meal.delete().await?;
                }
            }
            Subject::Workout => {
                Workout::query()
                    .filter(Workout::id.eq(id))
                    .filter(Workout::user_id.eq(member))
                    .delete()
                    .await?;
            }
            Subject::Memory => {
                Memory::query()
                    .filter(Memory::id.eq(id))
                    .filter(Memory::user_id.eq(member))
                    .delete()
                    .await?;
            }
            Subject::DailyTarget => {
                DailyTarget::query()
                    .filter(DailyTarget::id.eq(id))
                    .filter(DailyTarget::user_id.eq(member))
                    .delete()
                    .await?;
            }
        }

        Ok(())
    }
}

/// An Entry as it was at one moment, enough to recreate it under its own id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Snapshot {
    Meal(MealSnapshot),
    Workout(WorkoutSnapshot),
    WeighIn(WeighInSnapshot),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MealSnapshot {
    pub message_id: Option<i64>,
    pub slot: Slot,
    pub eaten_at: Timestamp,
    pub day: civil::Date,
    pub items: Vec<FoodItemSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoodItemSnapshot {
    pub name: String,
    pub amount: String,
    pub calories: i64,
    pub protein_g: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkoutSnapshot {
    pub message_id: Option<i64>,
    pub note: Option<String>,
    pub planned_day_id: Option<i64>,
    pub performed_at: Timestamp,
    pub sets: Vec<SetSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetSnapshot {
    pub exercise_id: i64,
    pub position: i64,
    pub weight_kg: Option<f64>,
    pub reps: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeighInSnapshot {
    pub weight_kg: f64,
    pub weighed_at: Timestamp,
}

impl Snapshot {
    pub async fn of_meal(meal: &Meal) -> laravel::Result<Self> {
        let items = meal
            .items()
            .await?
            .into_iter()
            .map(|item| FoodItemSnapshot {
                name: item.name,
                amount: item.amount,
                calories: item.calories,
                protein_g: item.protein_g,
            })
            .collect();

        Ok(Snapshot::Meal(MealSnapshot {
            message_id: meal.message_id,
            slot: meal.slot,
            eaten_at: meal.eaten_at,
            day: meal.day,
            items,
        }))
    }

    pub async fn of_workout(workout: &Workout) -> laravel::Result<Self> {
        let sets = WorkoutSet::query()
            .filter(WorkoutSet::workout_id.eq(workout.id))
            .order_by(WorkoutSet::position.asc())
            .get()
            .await?
            .into_iter()
            .map(|set| SetSnapshot {
                exercise_id: set.exercise_id,
                position: set.position,
                weight_kg: set.weight_kg,
                reps: set.reps,
            })
            .collect();

        Ok(Snapshot::Workout(WorkoutSnapshot {
            message_id: workout.message_id,
            note: workout.note.clone(),
            planned_day_id: workout.planned_day_id,
            performed_at: workout.performed_at,
            sets,
        }))
    }

    pub fn of_weigh_in(weigh_in: &WeighIn) -> Self {
        Snapshot::WeighIn(WeighInSnapshot {
            weight_kg: weigh_in.weight_kg,
            weighed_at: weigh_in.weighed_at,
        })
    }

    pub fn subject(&self) -> Subject {
        match self {
            Snapshot::Meal(_) => Subject::Meal,
            Snapshot::Workout(_) => Subject::Workout,
            Snapshot::WeighIn(_) => Subject::WeighIn,
        }
    }

    /// Puts the Entry back as it was: in place when it still exists, or created again under its old id,
    /// so the Cards and Activity items that point at it find it.
    async fn restore(&self, member_id: i64, id: i64) -> laravel::Result<()> {
        match self {
            Snapshot::Meal(before) => {
                match Meal::query()
                    .filter(Meal::id.eq(id))
                    .filter(Meal::user_id.eq(member_id))
                    .first()
                    .await?
                {
                    Some(mut meal) => {
                        update!(meal {
                            slot: before.slot,
                            eaten_at: before.eaten_at,
                            day: before.day
                        })
                        .await?;
                        FoodItem::query().filter(FoodItem::meal_id.eq(id)).delete().await?;
                    }
                    None => {
                        let meal = create!(Meal {
                            user_id: member_id,
                            message_id: before.message_id,
                            slot: before.slot,
                            eaten_at: before.eaten_at,
                            day: before.day,
                        })
                        .await?;
                        reclaim_id("meals", meal.id, id).await?;
                    }
                }
                for item in &before.items {
                    create!(FoodItem {
                        meal_id: id,
                        name: item.name.clone(),
                        amount: item.amount.clone(),
                        calories: item.calories,
                        protein_g: item.protein_g,
                    })
                    .await?;
                }
            }
            Snapshot::Workout(before) => {
                match Workout::query()
                    .filter(Workout::id.eq(id))
                    .filter(Workout::user_id.eq(member_id))
                    .first()
                    .await?
                {
                    Some(mut workout) => {
                        update!(workout {
                            note: before.note.clone(),
                            performed_at: before.performed_at
                        })
                        .await?;
                        WorkoutSet::query()
                            .filter(WorkoutSet::workout_id.eq(id))
                            .delete()
                            .await?;
                    }
                    None => {
                        let workout = create!(Workout {
                            user_id: member_id,
                            message_id: before.message_id,
                            note: before.note.clone(),
                            planned_day_id: before.planned_day_id,
                            performed_at: before.performed_at,
                        })
                        .await?;
                        reclaim_id("workouts", workout.id, id).await?;
                    }
                }
                for set in &before.sets {
                    create!(WorkoutSet {
                        workout_id: id,
                        exercise_id: set.exercise_id,
                        position: set.position,
                        weight_kg: set.weight_kg,
                        reps: set.reps,
                    })
                    .await?;
                }
            }
            Snapshot::WeighIn(before) => {
                match WeighIn::query()
                    .filter(WeighIn::id.eq(id))
                    .filter(WeighIn::user_id.eq(member_id))
                    .first()
                    .await?
                {
                    Some(mut weigh_in) => {
                        update!(weigh_in {
                            weight_kg: before.weight_kg,
                            weighed_at: before.weighed_at
                        })
                        .await?;
                    }
                    None => {
                        let weigh_in = create!(WeighIn {
                            user_id: member_id,
                            weight_kg: before.weight_kg,
                            weighed_at: before.weighed_at,
                        })
                        .await?;
                        reclaim_id("weigh_ins", weigh_in.id, id).await?;
                    }
                }
            }
        }

        Ok(())
    }
}

/// Gives a recreated row back the id it had before it was removed.
async fn reclaim_id(table: &str, new_id: i64, old_id: i64) -> laravel::Result<()> {
    db::table(table)
        .filter(col("id").eq(new_id))
        .update(values! { id: old_id })
        .await?;

    Ok(())
}

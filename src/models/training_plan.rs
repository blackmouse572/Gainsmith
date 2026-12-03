use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

/// How the Member handed over their PT's plan.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PlanSource {
    Text,
    Photo,
}

/// The PT's program. A plan read by the main model stays a draft until the Member confirms it; confirming
/// replaces the current plan but keeps it, so past Workouts still point at the Planned Days they followed.
#[model]
pub struct TrainingPlan {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub source: PlanSource,
    #[serde(skip)]
    pub photo_path: Option<String>,
    pub confirmed_at: Option<Timestamp>,
    pub replaced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One day of a Training Plan, on a weekday from 1 (Monday) to 7 (Sunday).
#[model]
pub struct PlannedDay {
    pub id: i64,
    pub training_plan_id: i64,
    pub weekday: i64,
    pub name: String,
    pub position: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An exercise on a Planned Day: target sets × reps, with an optional weight (none means bodyweight).
#[model]
pub struct PlannedExercise {
    pub id: i64,
    pub planned_day_id: i64,
    pub name: String,
    pub sets: i64,
    pub reps: i64,
    pub weight_kg: Option<f64>,
    pub position: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A plan as read or edited, before it is saved: what the main model returns and what the Member corrects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanDraft {
    pub name: String,
    pub days: Vec<DayDraft>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayDraft {
    pub weekday: i64,
    pub name: String,
    pub exercises: Vec<ExerciseTarget>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciseTarget {
    pub name: String,
    pub sets: i64,
    pub reps: i64,
    pub weight_kg: Option<f64>,
}

/// A Planned Day with its exercises, as pages and Cards show it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayOutline {
    pub id: i64,
    pub weekday: i64,
    pub name: String,
    pub exercises: Vec<ExerciseTarget>,
}

/// A whole Training Plan for a page.
#[derive(Clone, Debug, Serialize)]
pub struct PlanOutline {
    pub id: i64,
    pub name: String,
    pub source: PlanSource,
    pub confirmed_at: Option<Timestamp>,
    pub days: Vec<DayOutline>,
}

impl TrainingPlan {
    /// The confirmed plan the Member follows now.
    pub async fn current(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::confirmed_at.is_not_null())
            .filter(Self::replaced_at.is_null())
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// The latest plan read but not yet confirmed.
    pub async fn draft_of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::confirmed_at.is_null())
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// Saves what was read as a draft, replacing any older draft, so nothing counts until the Member confirms.
    pub async fn save_draft(
        member_id: i64,
        draft: &PlanDraft,
        source: PlanSource,
        photo_path: Option<String>,
    ) -> laravel::Result<Self> {
        db::transaction(async |_tx| {
            Self::query()
                .filter(Self::user_id.eq(member_id))
                .filter(Self::confirmed_at.is_null())
                .delete()
                .await?;
            let plan = create!(TrainingPlan {
                user_id: member_id,
                name: draft.name.clone(),
                source,
                photo_path,
            })
            .await?;
            for (position, day) in draft.days.iter().enumerate() {
                PlannedDay::save(plan.id, position as i64, day).await?;
            }

            Ok(plan)
        })
        .await
    }

    pub fn is_draft(&self) -> bool {
        self.confirmed_at.is_none()
    }

    /// Makes this draft the Member's plan. The plan it replaces is kept, marked replaced.
    pub async fn confirm(mut self) -> laravel::Result<Self> {
        if !self.is_draft() {
            return Ok(self);
        }
        let now = laravel::now().timestamp();

        db::transaction(async |_tx| {
            Self::query()
                .filter(Self::user_id.eq(self.user_id))
                .filter(Self::confirmed_at.is_not_null())
                .filter(Self::replaced_at.is_null())
                .update()
                .replaced_at(now)
                .await?;
            update!(self {
                confirmed_at: Some(now)
            })
            .await?;

            Ok(self)
        })
        .await
    }

    pub async fn days(&self) -> laravel::Result<Vec<DayOutline>> {
        let days = PlannedDay::query()
            .filter(PlannedDay::training_plan_id.eq(self.id))
            .order_by(PlannedDay::position.asc())
            .get()
            .await?;
        let mut outlines = Vec::with_capacity(days.len());
        for day in days {
            outlines.push(day.outline().await?);
        }

        Ok(outlines)
    }

    pub async fn outline(&self) -> laravel::Result<PlanOutline> {
        Ok(PlanOutline {
            id: self.id,
            name: self.name.clone(),
            source: self.source,
            confirmed_at: self.confirmed_at,
            days: self.days().await?,
        })
    }
}

impl PlannedDay {
    async fn save(training_plan_id: i64, position: i64, day: &DayDraft) -> laravel::Result<Self> {
        let planned = create!(PlannedDay {
            training_plan_id,
            weekday: day.weekday,
            name: day.name.clone(),
            position,
        })
        .await?;
        planned.save_exercises(&day.exercises).await?;

        Ok(planned)
    }

    async fn save_exercises(&self, exercises: &[ExerciseTarget]) -> laravel::Result<()> {
        for (position, exercise) in exercises.iter().enumerate() {
            create!(PlannedExercise {
                planned_day_id: self.id,
                name: exercise.name.clone(),
                sets: exercise.sets,
                reps: exercise.reps,
                weight_kg: exercise.weight_kg,
                position: position as i64,
            })
            .await?;
        }

        Ok(())
    }

    /// Replaces this day's name and exercises with the Member's corrections.
    pub async fn revise(mut self, name: String, exercises: &[ExerciseTarget]) -> laravel::Result<Self> {
        db::transaction(async |_tx| {
            PlannedExercise::query()
                .filter(PlannedExercise::planned_day_id.eq(self.id))
                .delete()
                .await?;
            self.save_exercises(exercises).await?;
            update!(self { name }).await?;

            Ok(self)
        })
        .await
    }

    /// The Planned Day of the Member's current plan that falls on `day`, or `None` on a rest day or with no plan.
    pub async fn for_day(member_id: i64, day: civil::Date) -> laravel::Result<Option<DayOutline>> {
        let Some(plan) = TrainingPlan::current(member_id).await? else {
            return Ok(None);
        };
        let planned = Self::query()
            .filter(Self::training_plan_id.eq(plan.id))
            .filter(Self::weekday.eq(weekday_of(day)))
            .order_by(Self::position.asc())
            .first()
            .await?;

        match planned {
            Some(planned) => Ok(Some(planned.outline().await?)),
            None => Ok(None),
        }
    }

    pub async fn outline(&self) -> laravel::Result<DayOutline> {
        let exercises = PlannedExercise::query()
            .filter(PlannedExercise::planned_day_id.eq(self.id))
            .order_by(PlannedExercise::position.asc())
            .get()
            .await?
            .into_iter()
            .map(|exercise| ExerciseTarget {
                name: exercise.name,
                sets: exercise.sets,
                reps: exercise.reps,
                weight_kg: exercise.weight_kg,
            })
            .collect();

        Ok(DayOutline {
            id: self.id,
            weekday: self.weekday,
            name: self.name.clone(),
            exercises,
        })
    }
}

/// 1 for Monday through 7 for Sunday.
pub fn weekday_of(day: civil::Date) -> i64 {
    i64::from(day.weekday().to_monday_one_offset())
}

/// "Mon" for 1 through "Sun" for 7.
pub fn weekday_short(weekday: i64) -> &'static str {
    match weekday {
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        6 => "Sat",
        _ => "Sun",
    }
}

/// "Monday" for 1 through "Sunday" for 7.
pub fn weekday_name(weekday: i64) -> &'static str {
    match weekday {
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "Sunday",
    }
}

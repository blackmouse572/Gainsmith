//! The steps a new Member goes through before the Thread unlocks. Later tickets add their steps here.

use serde::Serialize;

use crate::models::{AiConnection, BodyStats, DailyTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    BodyStats,
    FoodPreferences,
    AiConnection,
    TrainingPlan,
    DailyTarget,
}

impl Step {
    pub const ALL: [Step; 5] = [
        Step::BodyStats,
        Step::FoodPreferences,
        Step::AiConnection,
        Step::TrainingPlan,
        Step::DailyTarget,
    ];

    pub fn path(self) -> &'static str {
        match self {
            Step::BodyStats => "/onboarding/body",
            Step::FoodPreferences => "/onboarding/food",
            Step::AiConnection => "/onboarding/ai",
            Step::TrainingPlan => "/onboarding/training-plan",
            Step::DailyTarget => "/onboarding/daily-target",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Step::BodyStats => "Body",
            Step::FoodPreferences => "Food",
            Step::AiConnection => "Connect your AI",
            Step::TrainingPlan => "Training Plan",
            Step::DailyTarget => "Daily Target",
        }
    }

    /// Where this step sits in the flow, for the progress bar.
    pub fn progress(self) -> Progress {
        let index = Self::ALL.iter().position(|step| *step == self).unwrap_or_default();

        Progress {
            number: index + 1,
            total: Self::ALL.len(),
            label: self.label(),
            back: index.checked_sub(1).map(|previous| Self::ALL[previous].path()),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    pub number: usize,
    pub total: usize,
    pub label: &'static str,
    pub back: Option<&'static str>,
}

/// The first required step the Member hasn't finished, or `None` once the Thread is unlocked.
/// Food preferences and the Training Plan are optional, so the steps before them lead to them and this never does.
pub async fn next_step(member_id: i64) -> laravel::Result<Option<Step>> {
    if BodyStats::of(member_id).await?.is_none() {
        return Ok(Some(Step::BodyStats));
    }
    if !AiConnection::of(member_id)
        .await?
        .is_some_and(|connection| connection.is_ready())
    {
        return Ok(Some(Step::AiConnection));
    }
    if DailyTarget::current(member_id).await?.is_none() {
        return Ok(Some(Step::DailyTarget));
    }

    Ok(None)
}

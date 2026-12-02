//! The steps a new Member goes through before the Thread unlocks. Later tickets add their steps here.

use serde::Serialize;

use crate::models::{AiConnection, BodyStats, DailyTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    BodyStats,
    AiConnection,
    DailyTarget,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::BodyStats, Step::AiConnection, Step::DailyTarget];

    pub fn path(self) -> &'static str {
        match self {
            Step::BodyStats => "/onboarding/body",
            Step::AiConnection => "/onboarding/ai",
            Step::DailyTarget => "/onboarding/daily-target",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Step::BodyStats => "Body",
            Step::AiConnection => "Connect your AI",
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

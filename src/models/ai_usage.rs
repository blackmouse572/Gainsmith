use std::collections::BTreeSet;

use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::ai::{CatalogueModel, Provider, Usage};

/// The tokens one AI call spent on the Member's key, for the usage estimate in Settings.
#[model(table = "ai_usage")]
pub struct AiUsage {
    pub id: i64,
    pub user_id: i64,
    pub message_id: Option<i64>,
    pub provider: Provider,
    pub model: String,
    pub purpose: Purpose,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// US dollars, when the provider reported it; otherwise the estimate prices the tokens.
    pub cost: Option<f64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a call was for, the lines of the usage estimate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Message,
    MealPhoto,
    CheckIn,
}

impl AiUsage {
    pub async fn record(
        member_id: i64,
        message_id: Option<i64>,
        provider: Provider,
        model: &str,
        purpose: Purpose,
        usage: Usage,
    ) -> laravel::Result<()> {
        if usage.is_empty() {
            return Ok(());
        }

        create!(AiUsage {
            user_id: member_id,
            message_id,
            provider,
            model,
            purpose,
            input_tokens: usage.input_tokens as i64,
            output_tokens: usage.output_tokens as i64,
            cost: usage.cost,
        })
        .await?;

        Ok(())
    }

    fn usage(&self) -> Usage {
        Usage {
            input_tokens: self.input_tokens as u64,
            output_tokens: self.output_tokens as u64,
            cost: self.cost,
        }
    }
}

/// This month's spending on the Member's current provider, priced from that provider's catalogue.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MonthOfUsage {
    pub month: String,
    pub provider: Provider,
    pub cost: f64,
    pub cost_per_day: f64,
    pub tokens: u64,
    pub tokens_per_day: u64,
    pub lines: Vec<UsageLine>,
    /// Some calls ran on a model with no published price, so the cost leaves them out.
    pub partly_priced: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UsageLine {
    pub purpose: Purpose,
    /// Messages, photos or Check-ins the calls were for.
    pub count: usize,
    pub cost: f64,
}

impl MonthOfUsage {
    pub async fn of(
        member_id: i64,
        time_zone: &str,
        provider: Provider,
        catalogue: &[CatalogueModel],
    ) -> laravel::Result<Self> {
        let now = laravel::now().in_tz(time_zone)?;
        let month_start = now.first_of_month()?.start_of_day()?;
        let calls = AiUsage::query()
            .filter(AiUsage::user_id.eq(member_id))
            .filter(AiUsage::provider.eq(provider))
            .filter(AiUsage::created_at.ge(month_start.timestamp()))
            .get()
            .await?;

        Ok(Self::from_calls(
            &calls,
            catalogue,
            now.strftime("%B").to_string(),
            provider,
            now.day() as u64,
        ))
    }

    fn from_calls(
        calls: &[AiUsage],
        catalogue: &[CatalogueModel],
        month: String,
        provider: Provider,
        days: u64,
    ) -> Self {
        let mut partly_priced = false;
        let mut tokens = 0;
        let mut lines: Vec<UsageLine> = Vec::new();

        for purpose in [Purpose::Message, Purpose::MealPhoto, Purpose::CheckIn] {
            let of_purpose: Vec<&AiUsage> = calls.iter().filter(|call| call.purpose == purpose).collect();
            let mut cost = 0.0;
            for call in &of_purpose {
                tokens += call.usage().input_tokens + call.usage().output_tokens;
                let priced = catalogue
                    .iter()
                    .find(|model| model.id == call.model)
                    .and_then(|model| model.cost_of(&call.usage()))
                    .or(call.cost);
                match priced {
                    Some(priced) => cost += priced,
                    None => partly_priced = true,
                }
            }
            let count = of_purpose
                .iter()
                .filter_map(|call| call.message_id)
                .collect::<BTreeSet<_>>()
                .len();
            lines.push(UsageLine { purpose, count, cost });
        }

        let cost: f64 = lines.iter().map(|line| line.cost).sum();
        let days = days.max(1);

        Self {
            month,
            provider,
            cost,
            cost_per_day: cost / days as f64,
            tokens,
            tokens_per_day: tokens / days,
            lines,
            partly_priced,
        }
    }
}

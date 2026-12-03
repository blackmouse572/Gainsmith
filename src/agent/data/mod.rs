//! Read-only data tools the main model calls to answer a Member's questions about their own Entries.
//!
//! Each source of Entries is a module with its own `tools()` and `look_up()`. To add one (Meals, Workouts),
//! list its tools in [`tools`], route its calls in [`look_up`] and drop it from [`NOT_TRACKED`].
//! Every tool reads only the asking Member's rows and never writes.

mod weigh_ins;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::ai::{Tool, ToolCall};
use crate::models::User;

/// Entries the Member can't log yet, so the agent says so instead of looking for them.
pub const NOT_TRACKED: &str = "meals and workouts";

pub fn tools() -> Vec<Tool> {
    weigh_ins::tools()
}

/// Runs one tool call for `member`. Mistakes in the call go back to the model as an error it can read.
pub async fn look_up(member: &User, call: &ToolCall) -> laravel::Result<Value> {
    match weigh_ins::look_up(member, call).await? {
        Some(result) => Ok(result),
        None => Ok(error(format!("There is no tool called `{}`.", call.name))),
    }
}

fn arguments<T: DeserializeOwned>(call: &ToolCall) -> Result<T, Value> {
    let arguments = if call.arguments.is_null() {
        json!({})
    } else {
        call.arguments.clone()
    };

    serde_json::from_value(arguments).map_err(|reason| error(format!("Bad arguments for `{}`: {reason}", call.name)))
}

fn error(message: String) -> Value {
    json!({ "error": message })
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

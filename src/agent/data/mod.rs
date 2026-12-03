//! Read-only data tools the main model calls to answer a Member's questions about their own Entries.
//!
//! Each source of Entries is a module with its own `tools()` and `look_up()`, listed in [`tools`] and routed
//! in [`look_up`]. Every tool reads only the asking Member's rows and never writes.

mod meals;
mod weigh_ins;
mod workouts;

use laravel::time::civil;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::ai::{Tool, ToolCall};
use crate::models::User;

/// Days are listed one by one up to this many; longer ranges get the summary only.
const MOST_LISTED: usize = 31;

pub fn tools() -> Vec<Tool> {
    [weigh_ins::tools(), meals::tools(), workouts::tools()].concat()
}

/// Runs one tool call for `member`. Mistakes in the call go back to the model as an error it can read.
pub async fn look_up(member: &User, call: &ToolCall) -> laravel::Result<Value> {
    if let Some(result) = weigh_ins::look_up(member, call).await? {
        return Ok(result);
    }
    if let Some(result) = meals::look_up(member, call).await? {
        return Ok(result);
    }
    if let Some(result) = workouts::look_up(member, call).await? {
        return Ok(result);
    }

    Ok(error(format!("There is no tool called `{}`.", call.name)))
}

/// Two Days, both included. Either end may be left open.
#[derive(Deserialize)]
struct Range {
    from: Option<civil::Date>,
    to: Option<civil::Date>,
}

/// The JSON Schema of a [`Range`], with `extra` properties alongside.
fn range_parameters(extra: Value, required: &[&str]) -> Value {
    let mut properties = json!({
        "from": { "type": "string", "format": "date", "description": "First Day, YYYY-MM-DD." },
        "to": { "type": "string", "format": "date", "description": "Last Day, YYYY-MM-DD." },
    });
    if let (Some(properties), Some(extra)) = (properties.as_object_mut(), extra.as_object()) {
        properties.extend(extra.clone());
    }

    json!({ "type": "object", "properties": properties, "required": required })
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

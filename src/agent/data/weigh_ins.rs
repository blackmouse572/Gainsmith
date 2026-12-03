use laravel::time::civil;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{arguments, round1};
use crate::ai::{Tool, ToolCall};
use crate::day;
use crate::models::{User, WeighIn};

const SUMMARY: &str = "weigh_ins";
const NEAREST: &str = "weigh_in_near";

/// Readings are listed one by one up to this many; longer ranges get the summary only.
const MOST_READINGS: usize = 31;

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: SUMMARY.into(),
            description: "The Member's Weigh-ins between two Days (inclusive): how many, the average, \
                the lightest, heaviest, first and last reading, and the change from first to last. \
                Leave out `from` or `to` to reach back to the first Weigh-in or up to today."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string", "format": "date", "description": "First Day, YYYY-MM-DD." },
                    "to": { "type": "string", "format": "date", "description": "Last Day, YYYY-MM-DD." },
                },
            }),
        },
        Tool {
            name: NEAREST.into(),
            description:
                "The Member's Weigh-in closest to a Day, for questions like \"what did I weigh a month ago?\". \
                Says how many days away from the asked Day the reading is."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "day": { "type": "string", "format": "date", "description": "The Day, YYYY-MM-DD." },
                },
                "required": ["day"],
            }),
        },
    ]
}

/// `None` when the call isn't a Weigh-in tool.
pub async fn look_up(member: &User, call: &ToolCall) -> laravel::Result<Option<Value>> {
    let result = match call.name.as_str() {
        SUMMARY => match arguments::<Range>(call) {
            Ok(range) => summary(member, range).await?,
            Err(error) => error,
        },
        NEAREST => match arguments::<Near>(call) {
            Ok(near) => nearest(member, near.day).await?,
            Err(error) => error,
        },
        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[derive(Deserialize)]
struct Range {
    from: Option<civil::Date>,
    to: Option<civil::Date>,
}

#[derive(Deserialize)]
struct Near {
    day: civil::Date,
}

async fn summary(member: &User, range: Range) -> laravel::Result<Value> {
    let mut query = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .order_by(WeighIn::weighed_at.asc())
        .order_by(WeighIn::id.asc());
    if let Some(from) = range.from {
        query = query.filter(WeighIn::weighed_at.ge(day::starts_at(from, &member.time_zone)?));
    }
    if let Some(to) = range.to {
        query = query.filter(WeighIn::weighed_at.lt(day::starts_at(to.tomorrow()?, &member.time_zone)?));
    }
    let weigh_ins = query.get().await?;

    let (Some(first), Some(last)) = (weigh_ins.first(), weigh_ins.last()) else {
        return Ok(json!({ "count": 0, "note": "No Weigh-ins in this range." }));
    };
    let lightest = weigh_ins
        .iter()
        .min_by(|a, b| a.weight_kg.total_cmp(&b.weight_kg))
        .unwrap_or(first);
    let heaviest = weigh_ins
        .iter()
        .max_by(|a, b| a.weight_kg.total_cmp(&b.weight_kg))
        .unwrap_or(first);
    let total: f64 = weigh_ins.iter().map(|weigh_in| weigh_in.weight_kg).sum();
    let tz = &member.time_zone;

    let mut result = json!({
        "count": weigh_ins.len(),
        "average_kg": round1(total / weigh_ins.len() as f64),
        "lightest": reading(lightest, tz)?,
        "heaviest": reading(heaviest, tz)?,
        "first": reading(first, tz)?,
        "last": reading(last, tz)?,
        "change_kg": round1(last.weight_kg - first.weight_kg),
    });
    if weigh_ins.len() <= MOST_READINGS {
        result["readings"] = weigh_ins
            .iter()
            .map(|weigh_in| reading(weigh_in, tz))
            .collect::<laravel::Result<Vec<_>>>()?
            .into();
    }

    Ok(result)
}

async fn nearest(member: &User, asked: civil::Date) -> laravel::Result<Value> {
    let tz = &member.time_zone;
    let day_ends = day::starts_at(asked.tomorrow()?, tz)?;
    let before = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .filter(WeighIn::weighed_at.lt(day_ends))
        .order_by(WeighIn::weighed_at.desc())
        .first()
        .await?;
    let after = WeighIn::query()
        .filter(WeighIn::user_id.eq(member.id))
        .filter(WeighIn::weighed_at.ge(day_ends))
        .order_by(WeighIn::weighed_at.asc())
        .first()
        .await?;

    let mut candidates = Vec::new();
    for weigh_in in before.into_iter().chain(after) {
        let days_away = days_between(asked, day::of(weigh_in.weighed_at, tz)?)?;
        candidates.push((days_away, weigh_in));
    }
    let Some((days_away, closest)) = candidates.into_iter().min_by_key(|(days_away, _)| *days_away) else {
        return Ok(json!({ "found": false, "note": "The Member has no Weigh-ins yet." }));
    };

    Ok(json!({
        "found": true,
        "asked_day": asked.to_string(),
        "reading": reading(&closest, tz)?,
        "days_away": days_away,
    }))
}

fn reading(weigh_in: &WeighIn, time_zone: &str) -> laravel::Result<Value> {
    Ok(json!({
        "day": day::of(weigh_in.weighed_at, time_zone)?.to_string(),
        "time": day::clock(weigh_in.weighed_at, time_zone)?,
        "kg": round1(weigh_in.weight_kg),
    }))
}

fn days_between(a: civil::Date, b: civil::Date) -> laravel::Result<i32> {
    Ok(a.since(b)?.get_days().abs())
}

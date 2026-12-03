//! Meals and their Food Items: what the Member ate on a Day, and totals against the Daily Target.

use std::collections::{BTreeMap, HashMap};

use laravel::time::civil;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{MOST_LISTED, Range, arguments, range_parameters, round1};
use crate::ai::{Tool, ToolCall};
use crate::day;
use crate::models::{DailyTarget, FoodItem, Meal, User};

const EATING: &str = "eating";
const MEALS_ON: &str = "meals_on";
const FOODS: &str = "foods";

/// Matching Food Items are listed up to this many, newest first.
const MOST_FOODS: usize = 30;

pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: EATING.into(),
            description: "Calories and protein the Member ate each Day between two Days (inclusive), with \
                the Daily Target, how many Days hit it, the average over logged Days and the best and \
                worst Day. Today is still being eaten, so it is marked `so_far` and left out of the \
                averages and the target count. Leave out `from` or `to` to reach back to the first Meal \
                or up to today."
                .into(),
            parameters: range_parameters(json!({}), &[]),
        },
        Tool {
            name: MEALS_ON.into(),
            description: "Every Meal the Member logged on one Day, with its slot (breakfast, lunch, \
                dinner, snack), time and Food Items, each with amount, calories and protein, and the \
                Day's totals. For questions like \"what did I eat for lunch on Monday?\"."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "day": { "type": "string", "format": "date", "description": "The Day, YYYY-MM-DD." },
                },
                "required": ["day"],
            }),
        },
        Tool {
            name: FOODS.into(),
            description: "Food Items whose name contains `name` (any case), newest first, with the Day, \
                slot, amount, calories and protein of each and the totals. For questions like \"when \
                did I last have salmon?\" or \"how many eggs did I eat this week?\"."
                .into(),
            parameters: range_parameters(
                json!({ "name": { "type": "string", "description": "Part of the food's name, like \"egg\"." } }),
                &["name"],
            ),
        },
    ]
}

/// `None` when the call isn't a Meal tool.
pub async fn look_up(member: &User, call: &ToolCall) -> laravel::Result<Option<Value>> {
    let result = match call.name.as_str() {
        EATING => match arguments::<Range>(call) {
            Ok(range) => eating(member, range).await?,
            Err(error) => error,
        },
        MEALS_ON => match arguments::<On>(call) {
            Ok(on) => meals_on(member, on.day).await?,
            Err(error) => error,
        },
        FOODS => match arguments::<Search>(call) {
            Ok(search) => foods(member, search).await?,
            Err(error) => error,
        },
        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[derive(Deserialize)]
struct On {
    day: civil::Date,
}

#[derive(Deserialize)]
struct Search {
    name: String,
    #[serde(flatten)]
    range: Range,
}

/// The Member's Meals in the range, oldest first, each with its Food Items.
async fn meals_in(member: &User, range: &Range) -> laravel::Result<Vec<(Meal, Vec<FoodItem>)>> {
    let mut query = Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .order_by(Meal::eaten_at.asc())
        .order_by(Meal::id.asc());
    if let Some(from) = range.from {
        query = query.filter(Meal::day.ge(from));
    }
    if let Some(to) = range.to {
        query = query.filter(Meal::day.le(to));
    }
    let meals = query.get().await?;

    let mut items: HashMap<i64, Vec<FoodItem>> = HashMap::new();
    for item in FoodItem::query()
        .filter(FoodItem::meal_id.is_in(meals.iter().map(|meal| meal.id).collect::<Vec<_>>()))
        .order_by(FoodItem::id.asc())
        .get()
        .await?
    {
        items.entry(item.meal_id).or_default().push(item);
    }

    Ok(meals
        .into_iter()
        .map(|meal| {
            let items = items.remove(&meal.id).unwrap_or_default();
            (meal, items)
        })
        .collect())
}

#[derive(Clone, Copy, Default)]
struct Totals {
    kcal: i64,
    protein_g: f64,
    meals: usize,
}

impl Totals {
    fn add(&mut self, items: &[FoodItem]) {
        self.kcal += items.iter().map(|item| item.calories).sum::<i64>();
        self.protein_g += items.iter().map(|item| item.protein_g).sum::<f64>();
        self.meals += 1;
    }
}

async fn eating(member: &User, range: Range) -> laravel::Result<Value> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    let target = DailyTarget::current(member.id).await?;
    let mut days: BTreeMap<civil::Date, Totals> = BTreeMap::new();
    for (meal, items) in meals_in(member, &range).await? {
        days.entry(meal.day).or_default().add(&items);
    }

    let target_json = target
        .as_ref()
        .map(|target| json!({ "kcal": target.calories, "protein_g": target.protein_g }));
    if days.is_empty() {
        return Ok(json!({ "logged_days": 0, "target": target_json, "note": "No Meals in this range." }));
    }

    let on_target = |totals: &Totals| target.as_ref().map(|target| totals.kcal >= target.calories);
    let done: Vec<(&civil::Date, &Totals)> = days.iter().filter(|(day, _)| **day != today).collect();
    let mut result = json!({
        "logged_days": days.len(),
        "target": target_json,
    });
    if !done.is_empty() {
        let count = done.len() as f64;
        let highest = done.iter().max_by_key(|(_, totals)| totals.kcal).copied();
        let lowest = done.iter().min_by_key(|(_, totals)| totals.kcal).copied();
        result["finished_days"] = json!({
            "count": done.len(),
            "average_kcal": (done.iter().map(|(_, t)| t.kcal as f64).sum::<f64>() / count).round() as i64,
            "average_protein_g": round1(done.iter().map(|(_, t)| t.protein_g).sum::<f64>() / count),
            "days_on_target": target.as_ref().map(|_| done.iter().filter(|(_, t)| on_target(t) == Some(true)).count()),
            "highest": highest.map(|(day, totals)| day_totals(*day, totals, None)),
            "lowest": lowest.map(|(day, totals)| day_totals(*day, totals, None)),
        });
    }
    if days.len() <= MOST_LISTED {
        result["days"] = days
            .iter()
            .map(|(day, totals)| {
                let mut row = day_totals(*day, totals, on_target(totals).filter(|_| *day != today));
                if *day == today {
                    row["so_far"] = true.into();
                }
                row
            })
            .collect::<Vec<_>>()
            .into();
    }

    Ok(result)
}

fn day_totals(day: civil::Date, totals: &Totals, on_target: Option<bool>) -> Value {
    let mut row = json!({
        "day": day.to_string(),
        "weekday": day.strftime("%A").to_string(),
        "kcal": totals.kcal,
        "protein_g": round1(totals.protein_g),
        "meals": totals.meals,
    });
    if let Some(on_target) = on_target {
        row["on_target"] = on_target.into();
    }
    row
}

async fn meals_on(member: &User, day: civil::Date) -> laravel::Result<Value> {
    let range = Range {
        from: Some(day),
        to: Some(day),
    };
    let meals = meals_in(member, &range).await?;
    if meals.is_empty() {
        return Ok(json!({ "day": day.to_string(), "meals": [], "note": "No Meals logged on this Day." }));
    }

    let mut totals = Totals::default();
    let mut listed = Vec::new();
    for (meal, items) in &meals {
        totals.add(items);
        listed.push(json!({
            "slot": meal.slot,
            "time": day::clock(meal.eaten_at, &member.time_zone)?,
            "kcal": items.iter().map(|item| item.calories).sum::<i64>(),
            "protein_g": round1(items.iter().map(|item| item.protein_g).sum()),
            "items": items.iter().map(food).collect::<Vec<_>>(),
        }));
    }

    Ok(json!({
        "day": day.to_string(),
        "weekday": day.strftime("%A").to_string(),
        "meals": listed,
        "kcal": totals.kcal,
        "protein_g": round1(totals.protein_g),
    }))
}

async fn foods(member: &User, search: Search) -> laravel::Result<Value> {
    let wanted = search.name.trim().to_lowercase();
    if wanted.is_empty() {
        return Ok(json!({ "error": "Give part of a food's name, like \"egg\"." }));
    }

    let mut found = Vec::new();
    for (meal, items) in meals_in(member, &search.range).await?.into_iter().rev() {
        for item in items.iter().filter(|item| item.name.to_lowercase().contains(&wanted)) {
            found.push((meal.day, meal.slot, item.clone()));
        }
    }
    if found.is_empty() {
        return Ok(json!({ "count": 0, "note": format!("No Food Items named like \"{}\".", search.name.trim()) }));
    }

    let mut result = json!({
        "count": found.len(),
        "kcal": found.iter().map(|(_, _, item)| item.calories).sum::<i64>(),
        "protein_g": round1(found.iter().map(|(_, _, item)| item.protein_g).sum()),
        "items": found
            .iter()
            .take(MOST_FOODS)
            .map(|(day, slot, item)| {
                let mut row = food(item);
                row["day"] = day.to_string().into();
                row["slot"] = json!(slot);
                row
            })
            .collect::<Vec<_>>(),
    });
    if found.len() > MOST_FOODS {
        result["note"] = format!("Only the newest {MOST_FOODS} are listed; the totals count all of them.").into();
    }

    Ok(result)
}

fn food(item: &FoodItem) -> Value {
    json!({
        "name": item.name,
        "amount": item.amount,
        "kcal": item.calories,
        "protein_g": round1(item.protein_g),
    })
}

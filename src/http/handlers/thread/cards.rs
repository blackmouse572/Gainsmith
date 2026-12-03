use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};

use laravel::time::civil;

use crate::models::{Activity, Card, FoodItem, FoodItemView, Message, User};
use crate::today::Today;

/// Brings Cards up to date with the Entries they show: undone Activity items, edited Food Items, the Day's totals.
pub async fn refresh(member: &User, mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let cards = || messages.iter().flat_map(|message| message.cards.iter());

    let activity_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::WeighIn(card) => Some(card.activity_id),
            Card::Meal(card) => Some(card.activity_id),
            Card::Today(_) | Card::Question(_) | Card::Remembered(_) => None,
        })
        .collect();
    let meal_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::Meal(card) => Some(card.meal_id),
            _ => None,
        })
        .collect();
    let days: Vec<civil::Date> = cards()
        .filter_map(|card| match card {
            Card::Today(card) => Some(card.day),
            _ => None,
        })
        .collect();

    let undone = undone_activities(activity_ids).await?;
    let items = items_by_meal(meal_ids).await?;
    let mut totals = BTreeMap::new();
    for day in days {
        if let Entry::Vacant(entry) = totals.entry(day) {
            entry.insert(Today::on(member, day).await?);
        }
    }

    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        match card {
            Card::WeighIn(card) => card.undone = undone.contains(&card.activity_id),
            Card::Meal(card) => {
                card.undone = undone.contains(&card.activity_id);
                if let Some(items) = items.get(&card.meal_id) {
                    card.items = items.iter().map(FoodItemView::from).collect();
                }
            }
            Card::Today(card) => {
                let today = &totals[&card.day];
                card.kcal = Some(today.kcal);
                card.protein = Some(today.protein);
            }
            Card::Question(_) | Card::Remembered(_) => {}
        }
    }

    Ok(messages)
}

async fn undone_activities(ids: Vec<i64>) -> laravel::Result<Vec<i64>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Activity::query()
        .filter(Activity::id.is_in(ids))
        .filter(Activity::undone_at.is_not_null())
        .get()
        .await?
        .into_iter()
        .map(|activity| activity.id)
        .collect())
}

async fn items_by_meal(meal_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Vec<FoodItem>>> {
    if meal_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let mut items: HashMap<i64, Vec<FoodItem>> = HashMap::new();
    for item in FoodItem::query()
        .filter(FoodItem::meal_id.is_in(meal_ids))
        .order_by(FoodItem::id.asc())
        .get()
        .await?
    {
        items.entry(item.meal_id).or_default().push(item);
    }

    Ok(items)
}

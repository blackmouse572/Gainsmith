use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};

use laravel::time::civil;

use crate::models::{
    Activity, Card, CheckIn, ConfirmState, FoodItem, FoodItemView, Meal, Message, PlanCardState, TrainingPlan, User,
};
use crate::today::Today;

/// Brings Cards up to date with the Entries they show: undone Activity items, edited Food Items, the Day's totals,
/// confirmed or cancelled Training Plans and Check-ins.
pub async fn refresh(member: &User, mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let cards = || messages.iter().flat_map(|message| message.cards.iter());

    let activity_ids: Vec<i64> = cards().filter_map(Card::activity_id).collect();
    let meal_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::Meal(card) => Some(card.meal_id),
            _ => None,
        })
        .collect();
    let follow_up_meal_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::FollowUp(card) => Some(card.meal_id),
            _ => None,
        })
        .collect();
    let days: Vec<civil::Date> = cards()
        .filter_map(|card| match card {
            Card::Today(card) => Some(card.day),
            _ => None,
        })
        .collect();

    let plan_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::Plan(card) => Some(card.training_plan_id),
            _ => None,
        })
        .collect();

    let check_in_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::Confirm(card) => Some(card.check_in_id),
            _ => None,
        })
        .collect();

    let undone = undone_activities(activity_ids).await?;
    let check_ins = check_ins(check_in_ids).await?;
    let plans = plans(plan_ids).await?;
    let items = items_by_meal(meal_ids).await?;
    let open_follow_ups = open_follow_ups(follow_up_meal_ids).await?;
    let mut totals = BTreeMap::new();
    for day in days {
        if let Entry::Vacant(entry) = totals.entry(day) {
            entry.insert(Today::on(member, day).await?);
        }
    }

    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        if let Some(activity_id) = card.activity_id() {
            card.mark_undone(undone.contains(&activity_id));
        }
        match card {
            Card::Meal(card) => {
                if let Some(items) = items.get(&card.meal_id) {
                    card.items = items.iter().map(FoodItemView::from).collect();
                    card.low_confidence = Meal::is_low_confidence(items);
                }
                if card.undone {
                    card.photo_url = None;
                }
            }
            Card::Today(card) => {
                let today = &totals[&card.day];
                card.kcal = Some(today.kcal);
                card.protein = Some(today.protein);
            }
            Card::Plan(card) => {
                card.state = match plans.iter().find(|plan| plan.id == card.training_plan_id) {
                    None => PlanCardState::Cancelled,
                    Some(plan) if plan.replaced_at.is_some() => PlanCardState::Replaced,
                    Some(plan) if plan.confirmed_at.is_some() => PlanCardState::Saved,
                    Some(_) => PlanCardState::Pending,
                }
            }
            Card::Confirm(card) => {
                card.state = match check_ins.iter().find(|check_in| check_in.id == card.check_in_id) {
                    Some(check_in) if check_in.confirmed => ConfirmState::Confirmed,
                    Some(_) => ConfirmState::Pending,
                    None => ConfirmState::Cancelled,
                };
            }
            Card::FollowUp(card) => card.closed = !open_follow_ups.contains(&card.meal_id),
            Card::WeighIn(_)
            | Card::Workout(_)
            | Card::Question(_)
            | Card::Remembered(_)
            | Card::PlannedDay(_)
            | Card::CheckIn(_)
            | Card::FixAiKey(_) => {}
        }
    }

    Ok(messages)
}

/// The Meals whose follow-up question still waits for the Member's next message.
async fn open_follow_ups(meal_ids: Vec<i64>) -> laravel::Result<Vec<i64>> {
    if meal_ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(Meal::query()
        .filter(Meal::id.is_in(meal_ids))
        .filter(Meal::follow_up_closed_at.is_null())
        .get()
        .await?
        .into_iter()
        .map(|meal| meal.id)
        .collect())
}

async fn check_ins(ids: Vec<i64>) -> laravel::Result<Vec<CheckIn>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    CheckIn::query().filter(CheckIn::id.is_in(ids)).get().await
}

async fn plans(ids: Vec<i64>) -> laravel::Result<Vec<TrainingPlan>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    TrainingPlan::query().filter(TrainingPlan::id.is_in(ids)).get().await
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

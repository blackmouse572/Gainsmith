use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};

use laravel::time::{Timestamp, civil};

use crate::day;
use crate::models::{
    Activity, Card, CheckIn, ConfirmState, Exercise, FoodItem, FoodItemView, Meal, Message, PlanCardState,
    TrainingPlan, User, WeeklyReview, WeeklyReviewCard, WeighIn, Workout, WorkoutCardExercise, WorkoutCardSet,
    WorkoutSet,
};
use crate::today::Today;
use crate::weekly_review;

/// Brings Cards up to date with the Entries they show: undone Activity items, removed or corrected Entries, edited
/// Food Items, the Day's totals, confirmed or cancelled Training Plans and Check-ins, and applied or kept Weekly
/// Review proposals.
pub async fn refresh(member: &User, mut messages: Vec<Message>) -> laravel::Result<Vec<Message>> {
    let cards = || messages.iter().flat_map(|message| message.cards.iter());

    let activity_ids: Vec<i64> = cards()
        .filter_map(Card::activity_id)
        .chain(cards().flat_map(|card| match card {
            Card::Suggestion(card) => card.foods.iter().filter_map(|food| food.activity_id).collect(),
            _ => Vec::new(),
        }))
        .collect();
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

    let review_ids: Vec<i64> = cards()
        .filter_map(|card| match card {
            Card::WeeklyReview(card) => Some(card.weekly_review_id),
            _ => None,
        })
        .collect();

    let undone = undone_activities(activity_ids).await?;
    let reviews = weekly_reviews(member.id, review_ids).await?;
    let entries = Entries::of(cards()).await?;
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

    let moment = Moment {
        today: day::of(laravel::now().timestamp(), &member.time_zone)?,
        time_zone: &member.time_zone,
    };
    for card in messages.iter_mut().flat_map(|message| message.cards.iter_mut()) {
        if let Some(activity_id) = card.activity_id() {
            card.mark_undone(undone.contains(&activity_id) || entries.is_gone(card));
        }
        match card {
            Card::Meal(card) => {
                if let Some(at) = entries.meals.get(&card.meal_id) {
                    (card.time, card.at) = (moment.time(*at)?, moment.local(*at)?);
                }
                if let Some(items) = items.get(&card.meal_id) {
                    card.items = items.iter().map(FoodItemView::from).collect();
                    card.low_confidence = Meal::is_low_confidence(items);
                }
                if card.undone {
                    card.photo_url = None;
                }
            }
            Card::WeighIn(card) => {
                if let Some(weigh_in) = entries.weigh_in(card.activity_id) {
                    card.weight_kg = weigh_in.weight_kg;
                    card.weighed_at = weigh_in.weighed_at;
                    card.day = day::of(weigh_in.weighed_at, &member.time_zone)?;
                    (card.time, card.at) = (moment.time(weigh_in.weighed_at)?, moment.local(weigh_in.weighed_at)?);
                }
            }
            Card::Workout(card) => {
                if let Some(at) = entries.workouts.get(&card.workout_id) {
                    card.day = day::of(*at, &member.time_zone)?;
                    (card.time, card.at) = (moment.time(*at)?, moment.local(*at)?);
                }
                if let Some(exercises) = entries.exercises_of(card.workout_id, &card.exercises) {
                    card.exercises = exercises;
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
            Card::WeeklyReview(card) => {
                if let Some(review) = reviews.get(&card.weekly_review_id) {
                    card.state = review.state;
                }
            }
            Card::Suggestion(card) => {
                for food in &mut card.foods {
                    food.logged = food.activity_id.is_some_and(|id| !undone.contains(&id));
                }
            }
            Card::FollowUp(card) => card.closed = !open_follow_ups.contains(&card.meal_id),
            Card::Question(_) | Card::Remembered(_) | Card::PlannedDay(_) | Card::CheckIn(_) | Card::FixAiKey(_) => {}
        }
    }

    Ok(messages)
}

/// How a Card shows when its Entry happened.
struct Moment<'a> {
    today: civil::Date,
    time_zone: &'a str,
}

impl Moment<'_> {
    /// "07:30" today, "Thu 4 Dec · 07:30" on an earlier Day.
    fn time(&self, at: Timestamp) -> laravel::Result<String> {
        let clock = day::clock(at, self.time_zone)?;
        let on = day::of(at, self.time_zone)?;
        if on == self.today {
            return Ok(clock);
        }

        Ok(format!("{} · {clock}", on.strftime("%a %-d %b")))
    }

    /// "2026-12-04T07:30", where Change time starts.
    fn local(&self, at: Timestamp) -> laravel::Result<Option<String>> {
        Ok(Some(at.in_tz(self.time_zone)?.strftime("%Y-%m-%dT%H:%M").to_string()))
    }
}

async fn weekly_reviews(member_id: i64, ids: Vec<i64>) -> laravel::Result<HashMap<i64, WeeklyReviewCard>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let reviews = WeeklyReview::query().filter(WeeklyReview::id.is_in(ids)).get().await?;

    weekly_review::cards_of(member_id, &reviews).await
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

/// The Entries behind a page's Cards as they are now, so corrected and removed ones show.
struct Entries {
    /// Meal id to when it was eaten.
    meals: HashMap<i64, Timestamp>,
    /// Activity id to Weigh-in id, for the Weigh-in Cards.
    weighed: Vec<(i64, i64)>,
    weigh_ins: Vec<WeighIn>,
    /// Workout id to when it was done.
    workouts: HashMap<i64, Timestamp>,
    sets: Vec<WorkoutSet>,
    exercises: Vec<Exercise>,
}

impl Entries {
    async fn of(cards: impl Iterator<Item = &Card>) -> laravel::Result<Self> {
        let (mut meal_ids, mut workout_ids, mut weighed) = (Vec::new(), Vec::new(), Vec::new());
        for card in cards {
            match card {
                Card::Meal(card) => meal_ids.push(card.meal_id),
                Card::Workout(card) => workout_ids.push(card.workout_id),
                Card::WeighIn(card) => weighed.push(card.activity_id),
                _ => {}
            }
        }

        let meals = if meal_ids.is_empty() {
            HashMap::new()
        } else {
            Meal::query()
                .filter(Meal::id.is_in(meal_ids))
                .get()
                .await?
                .into_iter()
                .map(|meal| (meal.id, meal.eaten_at))
                .collect()
        };
        let weighed: Vec<(i64, i64)> = if weighed.is_empty() {
            Vec::new()
        } else {
            Activity::query()
                .filter(Activity::id.is_in(weighed))
                .get()
                .await?
                .into_iter()
                .map(|activity| (activity.id, activity.subject_id))
                .collect()
        };
        let weigh_in_ids: Vec<i64> = weighed.iter().map(|(_, weigh_in_id)| *weigh_in_id).collect();
        let weigh_ins = if weigh_in_ids.is_empty() {
            Vec::new()
        } else {
            WeighIn::query().filter(WeighIn::id.is_in(weigh_in_ids)).get().await?
        };
        let (workouts, sets) = if workout_ids.is_empty() {
            (HashMap::new(), Vec::new())
        } else {
            let workouts: HashMap<i64, Timestamp> = Workout::query()
                .filter(Workout::id.is_in(workout_ids))
                .get()
                .await?
                .into_iter()
                .map(|workout| (workout.id, workout.performed_at))
                .collect();
            let sets = WorkoutSet::query()
                .filter(WorkoutSet::workout_id.is_in(workouts.keys().copied().collect::<Vec<_>>()))
                .order_by(WorkoutSet::position.asc())
                .get()
                .await?;
            (workouts, sets)
        };
        let exercise_ids: Vec<i64> = sets.iter().map(|set| set.exercise_id).collect();
        let exercises = if exercise_ids.is_empty() {
            Vec::new()
        } else {
            Exercise::query().filter(Exercise::id.is_in(exercise_ids)).get().await?
        };

        Ok(Self {
            meals,
            weighed,
            weigh_ins,
            workouts,
            sets,
            exercises,
        })
    }

    /// The Entry a Card logged was removed by a correction.
    fn is_gone(&self, card: &Card) -> bool {
        match card {
            Card::Meal(card) => !self.meals.contains_key(&card.meal_id),
            Card::Workout(card) => !self.workouts.contains_key(&card.workout_id),
            Card::WeighIn(card) => self.weigh_in(card.activity_id).is_none(),
            _ => false,
        }
    }

    fn weigh_in(&self, activity_id: i64) -> Option<&WeighIn> {
        let (_, id) = self.weighed.iter().find(|(activity, _)| *activity == activity_id)?;

        self.weigh_ins.iter().find(|weigh_in| weigh_in.id == *id)
    }

    /// The Workout's sets as they are now, grouped by Exercise in the order they were done.
    fn exercises_of(&self, workout_id: i64, logged: &[WorkoutCardExercise]) -> Option<Vec<WorkoutCardExercise>> {
        if !self.workouts.contains_key(&workout_id) {
            return None;
        }

        let mut exercises: Vec<WorkoutCardExercise> = Vec::new();
        for set in self.sets.iter().filter(|set| set.workout_id == workout_id) {
            let row = set.reps.map(|reps| WorkoutCardSet {
                weight_kg: set.weight_kg,
                reps,
            });
            match exercises
                .iter_mut()
                .find(|exercise| exercise.exercise_id == set.exercise_id)
            {
                Some(exercise) => exercise.sets.extend(row),
                None => exercises.push(WorkoutCardExercise {
                    exercise_id: set.exercise_id,
                    name: self
                        .exercises
                        .iter()
                        .find(|exercise| exercise.id == set.exercise_id)
                        .map_or_else(String::new, |exercise| exercise.name.clone()),
                    new: logged
                        .iter()
                        .any(|exercise| exercise.exercise_id == set.exercise_id && exercise.new),
                    sets: row.into_iter().collect(),
                }),
            }
        }

        Some(exercises)
    }
}

//! The Weekly Review: every Sunday evening (a built-in Check-in) the agent looks back at the Member's week, decides
//! whether they are On Track, and after two weeks of Weigh-ins may propose a Daily Target change they can apply.

use std::collections::HashMap;

use laravel::db::Json;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan, civil};

use crate::agent::live;
use crate::day;
use crate::models::{
    Activity, Author, Card, DailyTarget, FoodItem, Meal, Message, PlannedDay, Proposal, ProposalState, ReviewStatus,
    Status, Subject, TargetSource, TrainingPlan, User, WeeklyReview, WeeklyReviewCard, WeighIn, Workout, weekly_review,
};
use crate::today::thousands;

/// On Track is gaining 0.25–0.5 kg a week, comparing this week's average Weigh-in with last week's.
const ON_TRACK_KG: (f64, f64) = (0.25, 0.5);
const RAISE_KCAL: i64 = 200;
const TRIM_KCAL: i64 = 150;

/// The Member's week in numbers, before it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    pub starts_on: civil::Date,
    pub ends_on: civil::Date,
    pub average_kg: Option<f64>,
    pub change_kg: Option<f64>,
    pub logged_days: i64,
    pub average_calories: i64,
    pub average_protein_g: i64,
    pub workouts: i64,
    pub planned_workouts: Option<i64>,
}

impl Week {
    /// The seven Days ending with the Day `at` falls in.
    pub async fn ending_at(member: &User, at: Timestamp) -> laravel::Result<Self> {
        let ends_on = day::of(at, &member.time_zone)?;
        let starts_on = ends_on.checked_sub(6.days())?;
        let starts = day::starts_at(starts_on, &member.time_zone)?;
        let ends = day::starts_at(ends_on.tomorrow()?, &member.time_zone)?;
        let last_week_starts = day::starts_at(starts_on.checked_sub(7.days())?, &member.time_zone)?;

        let average_kg = average_weight(member.id, starts, ends).await?;
        let last_week_kg = average_weight(member.id, last_week_starts, starts).await?;
        let change_kg = average_kg
            .zip(last_week_kg)
            .map(|(this_week, last_week)| round2(this_week - last_week));
        let (logged_days, average_calories, average_protein_g) = eating(member.id, starts_on, ends_on).await?;

        Ok(Self {
            starts_on,
            ends_on,
            average_kg: average_kg.map(round2),
            change_kg,
            logged_days,
            average_calories,
            average_protein_g,
            workouts: workouts(member.id, starts, ends).await?,
            planned_workouts: planned_workouts(member.id).await?,
        })
    }

    pub fn status(&self) -> ReviewStatus {
        match self.change_kg {
            None => ReviewStatus::TooEarly,
            Some(change) if (ON_TRACK_KG.0..=ON_TRACK_KG.1).contains(&change) => ReviewStatus::OnTrack,
            Some(_) => ReviewStatus::OffTrack,
        }
    }

    /// The new daily calories to propose: more when weight is flat or falling, less when gaining too fast.
    /// Nothing before two weeks of Weigh-ins, when On Track, or when the PT set the Daily Target.
    pub fn proposed_calories(&self, member: &User, target: Option<&DailyTarget>) -> Option<i64> {
        let change = self.change_kg?;
        let target = target.filter(|target| target.source != TargetSource::Pt)?;
        if !member.suggests_targets || self.status() != ReviewStatus::OffTrack {
            return None;
        }

        Some(if change < ON_TRACK_KG.0 {
            target.calories + RAISE_KCAL
        } else {
            target.calories - TRIM_KCAL
        })
    }
}

/// Posts the Weekly Review for the week ending now into the Member's Thread.
pub async fn post(member: &User) -> laravel::Result<()> {
    let week = Week::ending_at(member, laravel::now().timestamp()).await?;
    let target = DailyTarget::current(member.id).await?;
    let proposed_calories = week.proposed_calories(member, target.as_ref());
    let number = WeeklyReview::query()
        .filter(WeeklyReview::user_id.eq(member.id))
        .count()
        .await? as i64
        + 1;

    let mut review = create!(WeeklyReview {
        user_id: member.id,
        message_id: None::<i64>,
        week: number,
        starts_on: week.starts_on,
        ends_on: week.ends_on,
        status: week.status(),
        average_kg: week.average_kg,
        change_kg: week.change_kg,
        logged_days: week.logged_days,
        average_calories: week.average_calories,
        average_protein_g: week.average_protein_g,
        target_calories: target.as_ref().map_or(0, |target| target.calories),
        target_protein_g: target.as_ref().map_or(0, |target| target.protein_g),
        workouts: week.workouts,
        planned_workouts: week.planned_workouts,
        proposed_calories,
        proposal: proposed_calories.map(|_| Proposal::Pending),
        activity_id: None::<i64>,
    })
    .await?;

    let message = create!(Message {
        user_id: member.id,
        author: Author::Agent,
        text: text_of(&review, target.as_ref()),
        status: Status::Done,
        cards: (Json(vec![Card::WeeklyReview(WeeklyReviewCard::of(&review))])),
    })
    .await?;
    update!(review {
        message_id: Some(message.id)
    })
    .await?;

    live::updated(member.id, message.id).await
}

/// [Apply]: the proposed calories become the Daily Target, recorded as an Activity item the Member can undo.
/// A proposal made against a Daily Target that has since changed is left alone.
pub async fn apply(member: &User, mut review: WeeklyReview) -> laravel::Result<()> {
    let (Some(Proposal::Pending), Some(calories)) = (review.proposal, review.proposed_calories) else {
        return Ok(());
    };
    let Some(current) = DailyTarget::current(member.id).await? else {
        return Ok(());
    };
    if current.calories != review.target_calories || current.source == TargetSource::Pt {
        return Ok(());
    }

    laravel::db::transaction(async |_tx| {
        let target = create!(DailyTarget {
            user_id: member.id,
            calories,
            protein_g: current.protein_g,
            source: TargetSource::Adjusted,
        })
        .await?;
        let activity = create!(Activity {
            user_id: member.id,
            message_id: review.message_id,
            subject_type: Subject::DailyTarget,
            subject_id: target.id,
            summary: format!(
                "Daily Target {} → {} kcal from the Weekly Review",
                thousands(current.calories),
                thousands(calories)
            ),
            undone_at: None::<Timestamp>,
        })
        .await?;
        update!(review {
            proposal: Some(Proposal::Applied),
            activity_id: Some(activity.id),
        })
        .await
    })
    .await
}

/// [Keep as is]: the proposal is declined and nothing else changes.
pub async fn keep(mut review: WeeklyReview) -> laravel::Result<()> {
    if review.proposal != Some(Proposal::Pending) {
        return Ok(());
    }

    update!(review {
        proposal: Some(Proposal::Kept)
    })
    .await
}

/// Cards for the Member's Weekly Reviews, with where each proposal stands now.
pub async fn cards_of(member_id: i64, reviews: &[WeeklyReview]) -> laravel::Result<HashMap<i64, WeeklyReviewCard>> {
    let current = DailyTarget::current(member_id).await?;
    let activity_ids: Vec<i64> = reviews.iter().filter_map(|review| review.activity_id).collect();
    let undone: Vec<i64> = if activity_ids.is_empty() {
        Vec::new()
    } else {
        Activity::query()
            .filter(Activity::id.is_in(activity_ids))
            .filter(Activity::undone_at.is_not_null())
            .get()
            .await?
            .into_iter()
            .map(|activity| activity.id)
            .collect()
    };

    Ok(reviews
        .iter()
        .map(|review| {
            let state = match review.proposal {
                Some(Proposal::Applied) if review.activity_id.is_some_and(|id| undone.contains(&id)) => {
                    ProposalState::Undone
                }
                Some(Proposal::Applied) => ProposalState::Applied,
                Some(Proposal::Kept) => ProposalState::Kept,
                Some(Proposal::Pending) => match &current {
                    Some(target) if target.calories == review.target_calories && target.source != TargetSource::Pt => {
                        ProposalState::Pending
                    }
                    _ => ProposalState::Outdated,
                },
                None => ProposalState::Pending,
            };

            (
                review.id,
                WeeklyReviewCard {
                    state,
                    ..WeeklyReviewCard::of(review)
                },
            )
        })
        .collect())
}

fn text_of(review: &WeeklyReview, target: Option<&DailyTarget>) -> String {
    let opening = "Your Weekly Review is ready.";
    let rest = match (review.status, review.proposed_calories, review.change_kg) {
        (ReviewStatus::TooEarly, _, _) => {
            "I need two weeks of Weigh-ins before I can judge your trend, so keep weighing in.".to_owned()
        }
        (ReviewStatus::OnTrack, _, _) => "You're On Track, so your Daily Target stays as it is.".to_owned(),
        (ReviewStatus::OffTrack, Some(proposed), Some(change)) if proposed < review.target_calories => format!(
            "You gained {} kg, faster than the 0.5 kg a week we aim for, so I'd like to trim your Daily Target a \
             little.",
            weekly_review::kg(change)
        ),
        (ReviewStatus::OffTrack, Some(_), Some(change)) if change < -0.05 => {
            "Your weight went down, so I'd like to raise your Daily Target a little.".to_owned()
        }
        (ReviewStatus::OffTrack, Some(_), _) => {
            "Weight barely moved, so I'd like to raise your Daily Target a little.".to_owned()
        }
        (ReviewStatus::OffTrack, None, _) => match target {
            Some(target) if target.source == TargetSource::Pt => {
                "You're not On Track this week. Your PT set your Daily Target, so I'll leave any change to them."
                    .to_owned()
            }
            _ => "You're not On Track this week. Target suggestions are off in Settings, so your Daily Target stays \
                  as it is."
                .to_owned(),
        },
    };

    format!("{opening} {rest}")
}

async fn average_weight(member_id: i64, from: Timestamp, until: Timestamp) -> laravel::Result<Option<f64>> {
    let weights: Vec<f64> = WeighIn::query()
        .filter(WeighIn::user_id.eq(member_id))
        .filter(WeighIn::weighed_at.ge(from))
        .filter(WeighIn::weighed_at.lt(until))
        .get()
        .await?
        .into_iter()
        .map(|weigh_in| weigh_in.weight_kg)
        .collect();

    Ok((!weights.is_empty()).then(|| weights.iter().sum::<f64>() / weights.len() as f64))
}

/// Days with a Meal, and the average calories and protein over those Days only, so a Day the Member didn't log
/// doesn't read as a Day they didn't eat.
async fn eating(member_id: i64, from: civil::Date, until: civil::Date) -> laravel::Result<(i64, i64, i64)> {
    let meals = Meal::query()
        .filter(Meal::user_id.eq(member_id))
        .filter(Meal::day.ge(from))
        .filter(Meal::day.le(until))
        .get()
        .await?;
    let mut days: Vec<civil::Date> = meals.iter().map(|meal| meal.day).collect();
    days.sort();
    days.dedup();
    if days.is_empty() {
        return Ok((0, 0, 0));
    }

    let items = FoodItem::query()
        .filter(FoodItem::meal_id.is_in(meals.iter().map(|meal| meal.id).collect::<Vec<_>>()))
        .get()
        .await?;
    let logged = days.len() as i64;
    let calories: i64 = items.iter().map(|item| item.calories).sum();
    let protein: f64 = items.iter().map(|item| item.protein_g).sum();

    Ok((
        logged,
        (calories as f64 / logged as f64).round() as i64,
        (protein / logged as f64).round() as i64,
    ))
}

async fn workouts(member_id: i64, from: Timestamp, until: Timestamp) -> laravel::Result<i64> {
    Ok(Workout::query()
        .filter(Workout::user_id.eq(member_id))
        .filter(Workout::performed_at.ge(from))
        .filter(Workout::performed_at.lt(until))
        .count()
        .await? as i64)
}

/// A week of the Member's Training Plan has one Workout per Planned Day.
async fn planned_workouts(member_id: i64) -> laravel::Result<Option<i64>> {
    let Some(plan) = TrainingPlan::current(member_id).await? else {
        return Ok(None);
    };

    Ok(Some(
        PlannedDay::query()
            .filter(PlannedDay::training_plan_id.eq(plan.id))
            .count()
            .await? as i64,
    ))
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

//! The numbers behind the Progress page: the weight trend, eating against the Daily Target and strength per
//! Exercise. Every series is keyed by Day, so a 1 AM snack or a 3 AM Weigh-in counts for the Day before.

use std::collections::{BTreeMap, HashMap};

use laravel::prelude::*;
use laravel::time::{Dates, civil};
use serde::{Deserialize, Serialize};

use crate::day;
use crate::models::{BodyStats, DailyTarget, Estimate, Exercise, FoodItem, Meal, User, WeighIn, Workout, WorkoutSet};

/// How far back the charts reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Range {
    Week,
    #[default]
    Month,
    Quarter,
}

impl Range {
    pub fn days(self) -> i64 {
        match self {
            Self::Week => 7,
            Self::Month => 28,
            Self::Quarter => 91,
        }
    }
}

const AVERAGE_DAYS: i64 = 7;
/// Weigh-ins it takes before the 7-day average means anything.
pub const WEIGH_INS_FOR_AN_AVERAGE: usize = 4;
/// A PR stays marked as new for a week.
const NEW_RECORD_DAYS: i64 = 7;

#[derive(Debug, Serialize)]
pub struct Progress {
    pub range: Range,
    pub today: civil::Date,
    pub weight: Weight,
    pub eating: Eating,
    pub strength: Vec<Strength>,
}

impl Progress {
    pub async fn of(member: &User, range: Range) -> laravel::Result<Self> {
        let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
        let target = DailyTarget::current(member.id).await?;

        Ok(Self {
            range,
            today,
            weight: Weight::of(member, range, today, target.as_ref()).await?,
            eating: Eating::of(member, range, today, target.as_ref()).await?,
            strength: Strength::of(member, range, today).await?,
        })
    }
}

/// One Day on the weight chart.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeightDay {
    pub day: civil::Date,
    /// That Day's last Weigh-in.
    pub weight_kg: Option<f64>,
    /// The mean of the Day's and the previous six Days' Weigh-ins.
    pub average_kg: Option<f64>,
    /// Where the target pace says the 7-day average should be.
    pub target_kg: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Weight {
    pub days: Vec<WeightDay>,
    pub weigh_ins: usize,
    pub latest_kg: Option<f64>,
    pub average_kg: Option<f64>,
    /// The 7-day average now against seven Days ago.
    pub week_change_kg: Option<f64>,
    /// The 7-day average now against the Day before the range, or the first one inside it.
    pub range_change_kg: Option<f64>,
    pub goal_kg: Option<f64>,
    /// Expected gain a week when eating the Daily Target.
    pub pace_kg: Option<f64>,
}

impl Weight {
    async fn of(
        member: &User,
        range: Range,
        today: civil::Date,
        target: Option<&DailyTarget>,
    ) -> laravel::Result<Self> {
        let first_day = today.minus((range.days() - 1).days());
        let reach_back = first_day.minus((2 * AVERAGE_DAYS).days());
        let weigh_ins = WeighIn::query()
            .filter(WeighIn::user_id.eq(member.id))
            .filter(WeighIn::weighed_at.ge(day::starts_at(reach_back, &member.time_zone)?))
            .order_by(WeighIn::weighed_at.asc())
            .order_by(WeighIn::id.asc())
            .get()
            .await?;
        let mut daily = BTreeMap::new();
        for weigh_in in &weigh_ins {
            daily.insert(day::of(weigh_in.weighed_at, &member.time_zone)?, weigh_in.weight_kg);
        }

        let total = WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await? as usize;
        let stats = BodyStats::of(member.id).await?;
        let latest_kg = WeighIn::latest_of(member.id).await?.map(|weigh_in| weigh_in.weight_kg);
        let pace_kg = match (&stats, target, latest_kg) {
            // A target at maintenance has no pace worth drawing.
            (Some(stats), Some(target), Some(weight)) => Some(round(
                Estimate::for_member(stats, weight).weekly_gain_kg(target.calories),
                1,
            ))
            .filter(|pace| *pace != 0.0),
            _ => None,
        };

        Ok(Self::from_daily(
            &daily,
            first_day,
            today,
            total,
            latest_kg,
            stats.map(|s| s.goal_weight_kg),
            pace_kg,
        ))
    }

    pub fn from_daily(
        daily: &BTreeMap<civil::Date, f64>,
        first_day: civil::Date,
        today: civil::Date,
        weigh_ins: usize,
        latest_kg: Option<f64>,
        goal_kg: Option<f64>,
        pace_kg: Option<f64>,
    ) -> Self {
        let averaged = weigh_ins >= WEIGH_INS_FOR_AN_AVERAGE;
        let average_on = |day: civil::Date| averaged.then(|| average_kg(daily, day)).flatten();

        let mut days: Vec<WeightDay> = each_day(first_day, today)
            .map(|day| WeightDay {
                day,
                weight_kg: daily.get(&day).copied(),
                average_kg: average_on(day).map(|kg| round(kg, 2)),
                target_kg: None,
            })
            .collect();

        if let (Some(pace), Some(start)) = (pace_kg, days.iter().position(|day| day.average_kg.is_some())) {
            let (from, kg) = (days[start].day, days[start].average_kg.unwrap_or_default());
            for day in &mut days[start..] {
                let weeks = from.until(day.day).map_or(0, |span| span.get_days()) as f64 / 7.0;
                day.target_kg = Some(round(kg + pace * weeks, 2));
            }
        }

        let before = average_on(first_day.minus(1.day())).or_else(|| days.iter().find_map(|day| day.average_kg));
        let average_kg = average_on(today).map(|kg| round(kg, 2));
        let week_ago = average_on(today.minus(AVERAGE_DAYS.days()));

        Self {
            days,
            weigh_ins,
            latest_kg,
            average_kg,
            week_change_kg: average_kg.zip(week_ago).map(|(now, then)| round(now - then, 1)),
            range_change_kg: average_kg.zip(before).map(|(now, then)| round(now - then, 1)),
            goal_kg,
            pace_kg,
        }
    }
}

fn average_kg(daily: &BTreeMap<civil::Date, f64>, day: civil::Date) -> Option<f64> {
    let window: Vec<f64> = daily
        .range(day.minus((AVERAGE_DAYS - 1).days())..=day)
        .map(|(_, kg)| *kg)
        .collect();
    (!window.is_empty()).then(|| window.iter().sum::<f64>() / window.len() as f64)
}

/// One bar on the eating chart: a Day in the week view, seven Days in the longer ones.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EatingBar {
    pub from: civil::Date,
    pub until: civil::Date,
    /// Average calories a Day over the logged Days in the bar, or the Day's total so far for today.
    pub kcal: i64,
    pub protein_g: i64,
    pub logged_days: usize,
    pub on_target: bool,
    /// Today, still being eaten.
    pub so_far: bool,
}

#[derive(Debug, Serialize)]
pub struct Eating {
    pub bars: Vec<EatingBar>,
    pub target_kcal: Option<i64>,
    pub target_protein_g: Option<i64>,
    /// Averages over the logged Days of the last seven, not counting today.
    pub week: WeekOfEating,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct WeekOfEating {
    pub kcal: Option<i64>,
    pub protein_g: Option<i64>,
    pub logged_days: usize,
    pub days_on_target: usize,
}

impl Eating {
    async fn of(
        member: &User,
        range: Range,
        today: civil::Date,
        target: Option<&DailyTarget>,
    ) -> laravel::Result<Self> {
        let first_day = today.minus((range.days() - 1).days());
        let meals = Meal::query()
            .filter(Meal::user_id.eq(member.id))
            .filter(Meal::day.ge(first_day))
            .filter(Meal::day.le(today))
            .get()
            .await?;
        let day_of: HashMap<i64, civil::Date> = meals.iter().map(|meal| (meal.id, meal.day)).collect();
        let items = FoodItem::query()
            .filter(FoodItem::meal_id.is_in(day_of.keys().copied().collect::<Vec<_>>()))
            .get()
            .await?;

        let mut eaten: BTreeMap<civil::Date, (i64, f64)> = meals.iter().map(|meal| (meal.day, (0, 0.0))).collect();
        for item in items {
            let totals = eaten.entry(day_of[&item.meal_id]).or_default();
            totals.0 += item.calories;
            totals.1 += item.protein_g;
        }

        Ok(Self::from_eaten(
            &eaten,
            range,
            today,
            target.map(|target| target.calories),
            target.map(|target| target.protein_g),
        ))
    }

    pub fn from_eaten(
        eaten: &BTreeMap<civil::Date, (i64, f64)>,
        range: Range,
        today: civil::Date,
        target_kcal: Option<i64>,
        target_protein_g: Option<i64>,
    ) -> Self {
        let bar = |from: civil::Date, until: civil::Date| {
            let so_far = range == Range::Week && from == today;
            let days: Vec<(i64, f64)> = eaten
                .range(from..=until)
                .filter(|(day, _)| so_far || **day != today)
                .map(|(_, totals)| *totals)
                .collect();
            let (kcal, protein_g) = mean(&days);
            EatingBar {
                from,
                until,
                kcal,
                protein_g,
                logged_days: days.len(),
                on_target: !so_far && !days.is_empty() && target_kcal.is_some_and(|target| kcal >= target),
                so_far,
            }
        };

        let bars = match range {
            Range::Week => each_day(today.minus(6.days()), today)
                .map(|day| bar(day, day))
                .collect(),
            _ => {
                let weeks = range.days() / 7;
                (0..weeks)
                    .rev()
                    .map(|back| {
                        let until = today.minus((back * 7).days());
                        bar(until.minus(6.days()), until)
                    })
                    .collect()
            }
        };

        let week: Vec<(i64, f64)> = eaten
            .range(today.minus(6.days())..today)
            .map(|(_, totals)| *totals)
            .collect();
        let (kcal, protein_g) = mean(&week);

        Self {
            bars,
            target_kcal,
            target_protein_g,
            week: WeekOfEating {
                kcal: (!week.is_empty()).then_some(kcal),
                protein_g: (!week.is_empty()).then_some(protein_g),
                logged_days: week.len(),
                days_on_target: target_kcal.map_or(0, |target| week.iter().filter(|(kcal, _)| *kcal >= target).count()),
            },
        }
    }
}

fn mean(days: &[(i64, f64)]) -> (i64, i64) {
    if days.is_empty() {
        return (0, 0);
    }
    let count = days.len() as f64;
    (
        (days.iter().map(|(kcal, _)| *kcal as f64).sum::<f64>() / count).round() as i64,
        (days.iter().map(|(_, protein)| *protein).sum::<f64>() / count).round() as i64,
    )
}

/// A set as the strength chart shows it. No weight means bodyweight, compared by reps.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TopSet {
    pub day: civil::Date,
    pub weight_kg: Option<f64>,
    pub reps: i64,
    /// Heavier than every earlier session, or the same weight for more reps.
    pub record: bool,
}

impl TopSet {
    /// Heavier, or the same weight for more reps.
    pub fn beats(&self, other: &Self) -> bool {
        let (mine, theirs) = (self.weight_kg.unwrap_or(0.0), other.weight_kg.unwrap_or(0.0));
        mine > theirs || (mine == theirs && self.reps > other.reps)
    }
}

#[derive(Debug, Serialize)]
pub struct Strength {
    pub id: i64,
    pub name: String,
    /// Top set per session in the range, oldest first.
    pub sessions: Vec<TopSet>,
    pub best: TopSet,
    /// The best set was lifted in the last week.
    pub new_record: bool,
    pub last_day: civil::Date,
}

impl Strength {
    async fn of(member: &User, range: Range, today: civil::Date) -> laravel::Result<Vec<Self>> {
        let names: HashMap<i64, String> = Exercise::of(member.id)
            .await?
            .into_iter()
            .map(|exercise| (exercise.id, exercise.name))
            .collect();
        let workouts = Workout::query().filter(Workout::user_id.eq(member.id)).get().await?;
        let mut performed = HashMap::new();
        for workout in &workouts {
            performed.insert(
                workout.id,
                (workout.performed_at, day::of(workout.performed_at, &member.time_zone)?),
            );
        }
        let sets = WorkoutSet::query()
            .filter(WorkoutSet::workout_id.is_in(performed.keys().copied().collect::<Vec<_>>()))
            .get()
            .await?;

        // Per Exercise, the top set of each Workout in the order they were performed.
        let mut sessions: HashMap<i64, BTreeMap<(laravel::time::Timestamp, i64), TopSet>> = HashMap::new();
        for set in sets.iter().filter(|set| names.contains_key(&set.exercise_id)) {
            let Some(reps) = set.reps else {
                continue;
            };
            let (at, day) = performed[&set.workout_id];
            let candidate = TopSet {
                day,
                weight_kg: set.weight_kg,
                reps,
                record: false,
            };
            sessions
                .entry(set.exercise_id)
                .or_default()
                .entry((at, set.workout_id))
                .and_modify(|top| {
                    if candidate.beats(top) {
                        *top = candidate;
                    }
                })
                .or_insert(candidate);
        }

        let first_day = today.minus((range.days() - 1).days());
        let mut strength: Vec<Self> = sessions
            .into_iter()
            .filter_map(|(id, sessions)| {
                let history = with_records(sessions.into_values().collect());
                Self::from_history(id, names[&id].clone(), history, first_day, today)
            })
            .collect();
        strength.sort_by(|a, b| b.last_day.cmp(&a.last_day).then_with(|| a.name.cmp(&b.name)));

        Ok(strength)
    }

    fn from_history(
        id: i64,
        name: String,
        history: Vec<TopSet>,
        first_day: civil::Date,
        today: civil::Date,
    ) -> Option<Self> {
        let best = history
            .iter()
            .copied()
            .reduce(|best, set| if set.beats(&best) { set } else { best })?;
        let last_day = history.last()?.day;

        Some(Self {
            id,
            name,
            sessions: history.into_iter().filter(|set| set.day >= first_day).collect(),
            new_record: best.record && best.day > today.minus(NEW_RECORD_DAYS.days()),
            best,
            last_day,
        })
    }
}

/// Marks each session whose top set beats every earlier one. The first session sets the bar and is not a record.
pub fn with_records(mut sessions: Vec<TopSet>) -> Vec<TopSet> {
    let mut best: Option<TopSet> = None;
    for set in &mut sessions {
        set.record = best.is_some_and(|best| set.beats(&best));
        if best.is_none_or(|best| set.beats(&best)) {
            best = Some(*set);
        }
    }
    sessions
}

fn each_day(from: civil::Date, until: civil::Date) -> impl Iterator<Item = civil::Date> {
    std::iter::successors(Some(from), move |day| day.tomorrow().ok().filter(|next| *next <= until))
}

fn round(value: f64, places: i32) -> f64 {
    let factor = 10f64.powi(places);
    (value * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> civil::Date {
        text.parse().unwrap()
    }

    fn set(day: &str, weight_kg: f64, reps: i64) -> TopSet {
        TopSet {
            day: date(day),
            weight_kg: Some(weight_kg),
            reps,
            record: false,
        }
    }

    #[test]
    fn the_seven_day_average_covers_the_day_and_six_before() {
        let daily: BTreeMap<_, _> = [
            (date("2026-11-20"), 60.0),
            (date("2026-11-24"), 61.0),
            (date("2026-11-26"), 62.0),
            (date("2026-11-27"), 63.0),
        ]
        .into();

        let weight = Weight::from_daily(
            &daily,
            date("2026-11-21"),
            date("2026-11-27"),
            4,
            Some(63.0),
            Some(65.0),
            Some(0.4),
        );

        let on = |day: &str| weight.days.iter().find(|row| row.day == date(day)).unwrap();
        assert_eq!(on("2026-11-21").average_kg, Some(60.0));
        // 20 Nov falls out of the window on 27 Nov: (61 + 62 + 63) / 3.
        assert_eq!(weight.average_kg, Some(62.0));
        assert_eq!(on("2026-11-26").average_kg, Some(61.0));
        assert_eq!(on("2026-11-26").weight_kg, Some(62.0));
        assert_eq!(on("2026-11-25").weight_kg, None);
        assert_eq!(weight.range_change_kg, Some(2.0));
        // The target pace starts at the first average and climbs 0.4 kg a week.
        assert_eq!(on("2026-11-21").target_kg, Some(60.0));
        assert_eq!(on("2026-11-27").target_kg, Some(60.34));
    }

    #[test]
    fn no_average_before_four_weigh_ins() {
        let daily: BTreeMap<_, _> = [(date("2026-11-26"), 61.0), (date("2026-11-27"), 61.4)].into();

        let weight = Weight::from_daily(
            &daily,
            date("2026-11-21"),
            date("2026-11-27"),
            2,
            Some(61.4),
            None,
            None,
        );

        assert!(
            weight
                .days
                .iter()
                .all(|day| day.average_kg.is_none() && day.target_kg.is_none())
        );
        assert_eq!(weight.average_kg, None);
        assert_eq!(weight.days.iter().filter(|day| day.weight_kg.is_some()).count(), 2);
    }

    #[test]
    fn the_week_of_eating_leaves_out_today() {
        let eaten: BTreeMap<_, _> = [
            (date("2026-11-20"), (3000, 150.0)),
            (date("2026-11-21"), (2400, 100.0)),
            (date("2026-11-23"), (2700, 121.0)),
            (date("2026-11-27"), (800, 40.0)),
        ]
        .into();

        let eating = Eating::from_eaten(&eaten, Range::Week, date("2026-11-27"), Some(2600), Some(120));

        assert_eq!(
            eating.week,
            WeekOfEating {
                kcal: Some(2550),
                protein_g: Some(111),
                logged_days: 2,
                days_on_target: 1
            }
        );
        assert_eq!(eating.bars.len(), 7);
        assert_eq!(eating.bars[0].from, date("2026-11-21"));
        let today = eating.bars.last().unwrap();
        assert!(today.so_far && !today.on_target);
        assert_eq!(today.kcal, 800);
    }

    #[test]
    fn longer_ranges_average_each_week() {
        let eaten: BTreeMap<_, _> = [
            (date("2026-11-01"), (2000, 90.0)),
            (date("2026-11-20"), (3000, 150.0)),
            (date("2026-11-21"), (2400, 100.0)),
            (date("2026-11-27"), (800, 40.0)),
        ]
        .into();

        let eating = Eating::from_eaten(&eaten, Range::Month, date("2026-11-27"), Some(2600), None);

        assert_eq!(eating.bars.len(), 4);
        assert_eq!(
            (eating.bars[0].from, eating.bars[0].until),
            (date("2026-10-31"), date("2026-11-06"))
        );
        assert_eq!(eating.bars[0].kcal, 2000);
        // The last week has 21 Nov and today; today is still being eaten, so only 21 Nov counts.
        assert_eq!((eating.bars[3].kcal, eating.bars[3].logged_days), (2400, 1));
        assert_eq!((eating.bars[2].kcal, eating.bars[2].logged_days), (3000, 1));
        assert!(eating.bars[2].on_target);
    }

    #[test]
    fn records_beat_every_earlier_session() {
        let history = with_records(vec![
            set("2026-11-01", 75.0, 5),
            set("2026-11-04", 75.0, 6),
            set("2026-11-08", 72.5, 8),
            set("2026-11-11", 80.0, 5),
            set("2026-11-15", 80.0, 5),
        ]);

        let records: Vec<bool> = history.iter().map(|set| set.record).collect();
        assert_eq!(records, [false, true, false, true, false]);
    }
}

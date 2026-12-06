use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub time_zone: String,
    /// No Check-ins between these local times; they wait until the window ends.
    #[default]
    pub quiet_from: civil::Time,
    #[default]
    pub quiet_until: civil::Time,
    /// The Weekly Review may propose a new Daily Target.
    #[default]
    pub suggests_targets: bool,
    #[default]
    pub units: Units,
    /// The language the coach replies in. Menus stay English.
    #[default]
    pub language: Language,
    #[default]
    pub appearance: Appearance,
    /// The first Day of the Member's week; the Weekly Review falls on the Day before it.
    #[default]
    pub week_starts: WeekStart,
    #[default]
    pub reads_photos: bool,
    /// Asks one short question instead of guessing what a message is or how much was on a plate.
    #[default]
    pub asks_when_unsure: bool,
    /// The afternoon pace Check-in offers a Suggestion when the Member is behind.
    #[default]
    pub suggests_meals: bool,
    /// Saves facts the Member mentions as Memories.
    #[default]
    pub remembers: bool,
    /// Lets a message replace the current Training Plan, after a Confirm Card.
    #[default]
    pub edits_plan_from_chat: bool,
    /// Adds about_me and coach_style to every message; off keeps them without using them.
    #[default]
    pub uses_instructions: bool,
    /// Sends small talk and questions to the conversation agent instead of the intent agent (beta).
    #[default]
    pub converses: bool,
    #[default]
    pub about_me: String,
    #[default]
    pub coach_style: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// kg and cm.
    #[default]
    Metric,
    /// lb and ft·in.
    Imperial,
    /// st·lb for body weight, lb for loads, ft·in for height.
    Stone,
}

const POUNDS_PER_KG: f64 = 2.204_622_621_8;

impl Units {
    /// "62.3 kg", "137.3 lb" or "9 st 11 lb".
    pub fn body_weight(self, kg: f64) -> String {
        match self {
            Units::Metric => format!("{} kg", one_decimal(kg)),
            Units::Imperial => format!("{} lb", one_decimal(kg * POUNDS_PER_KG)),
            Units::Stone => {
                let pounds = (kg * POUNDS_PER_KG).round() as i64;
                format!("{} st {} lb", pounds / 14, pounds % 14)
            }
        }
    }

    /// A weight change: "+0.4 kg" or "+0.9 lb".
    pub fn change(self, kg: f64) -> String {
        let (value, unit) = match self {
            Units::Metric => (kg, "kg"),
            Units::Imperial | Units::Stone => (kg * POUNDS_PER_KG, "lb"),
        };
        let sign = if (value * 10.0).round() > 0.0 { "+" } else { "" };

        format!("{sign}{} {unit}", one_decimal(value))
    }

    /// A number the Member typed with no unit, read in their units: kg, or lb. Stone Members who type a small
    /// number mean stones ("9.5").
    pub fn to_kg(self, value: f64) -> f64 {
        match self {
            Units::Metric => value,
            Units::Stone if value < 30.0 => value * 14.0 / POUNDS_PER_KG,
            Units::Imperial | Units::Stone => value / POUNDS_PER_KG,
        }
    }

    /// For the coach's prompt.
    pub fn describe(self) -> &'static str {
        match self {
            Units::Metric => "kilograms and centimetres",
            Units::Imperial => "pounds (lb) and feet and inches",
            Units::Stone => {
                "stones and pounds (like 9 st 11 lb) for body weight, pounds for lifted loads, and feet \
                             and inches"
            }
        }
    }
}

pub fn pounds(kg: f64) -> f64 {
    kg * POUNDS_PER_KG
}

pub fn kilograms(pounds: f64) -> f64 {
    pounds / POUNDS_PER_KG
}

fn one_decimal(value: f64) -> String {
    // Adding 0.0 turns -0.0 into 0.0.
    let rounded = (value * 10.0).round() / 10.0 + 0.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    En,
    Vi,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Vi => "Vietnamese",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    /// Follows the device.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WeekStart {
    #[default]
    Monday,
    Saturday,
    Sunday,
}

impl WeekStart {
    /// The Weekly Review's Day, the last of the week, with Monday as 1 and Sunday as 7.
    pub fn review_weekday(self) -> i64 {
        match self {
            WeekStart::Monday => 7,
            WeekStart::Saturday => 5,
            WeekStart::Sunday => 6,
        }
    }

    /// "Sun", the Weekly Review's Day in Settings.
    pub fn review_day(self) -> &'static str {
        match self {
            WeekStart::Monday => "Sun",
            WeekStart::Saturday => "Fri",
            WeekStart::Sunday => "Sat",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_weight_reads_in_each_unit() {
        assert_eq!(Units::Metric.body_weight(62.34), "62.3 kg");
        assert_eq!(Units::Imperial.body_weight(62.3), "137.3 lb");
        assert_eq!(Units::Stone.body_weight(62.3), "9 st 11 lb");
    }

    #[test]
    fn bare_numbers_are_read_in_the_members_units() {
        assert_eq!(Units::Metric.to_kg(62.3), 62.3);
        assert!((Units::Imperial.to_kg(137.3) - 62.28).abs() < 0.01);
        assert!((Units::Stone.to_kg(9.5) - 60.33).abs() < 0.01);
    }

    #[test]
    fn changes_carry_a_sign() {
        assert_eq!(Units::Metric.change(0.4), "+0.4 kg");
        assert_eq!(Units::Imperial.change(-0.4), "-0.9 lb");
        assert_eq!(Units::Metric.change(0.0), "0 kg");
    }
}

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};

use super::Reply;
use crate::day;
use crate::models::{Activity, Card, Subject, Units, User, WeighIn, WeighInCard, kilograms};

const LIGHTEST_KG: f64 = 30.0;
const HEAVIEST_KG: f64 = 250.0;
const POUND_SUFFIXES: [&str; 3] = ["lbs", "lb", "pounds"];

/// "62.3", "62,3", "62.3 kg" or "137 lb" and nothing else, so plain matching can log it without a model. A bare
/// number is read in the Member's units later; here any body weight in kg or lb will do.
pub fn is_bare(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    let (number, in_pounds) = match POUND_SUFFIXES.iter().find_map(|suffix| text.strip_suffix(suffix)) {
        Some(number) => (number, true),
        None => (text.strip_suffix("kg").unwrap_or(&text), false),
    };
    let number = number.trim();
    let weight = parse(number).filter(|_| number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ','));

    weight.is_some_and(|weight| {
        is_body_weight(weight) || (in_pounds || number.len() >= 3) && is_body_weight(kilograms(weight))
    })
}

/// The first number in the text that could be a body weight, in kg: "kg" or "lb" after it says which, and the
/// Member's units decide a bare number. "9 st 11" reads as stones and pounds.
pub fn find(text: &str, units: Units) -> Option<f64> {
    let lower = text.to_lowercase();
    if let Some(kg) = stones(&lower) {
        return Some(kg);
    }
    let mut rest = lower.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let after = &rest[start..];
        let end = after
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .unwrap_or(after.len());
        let unit = after[end..].trim_start();
        let kg = parse(&after[..end]).map(|value| {
            if unit.starts_with("kg") {
                value
            } else if POUND_SUFFIXES.iter().any(|suffix| unit.starts_with(suffix)) {
                kilograms(value)
            } else {
                units.to_kg(value)
            }
        });
        if let Some(kg) = kg.filter(|kg| is_body_weight(*kg)) {
            return Some(round2(kg));
        }
        rest = &after[end..];
    }

    None
}

/// "9 st 11", "9st 11 lb" or "9 st".
fn stones(text: &str) -> Option<f64> {
    let (before, after) = text.split_once("st")?;
    let stones: f64 = parse(before.split_whitespace().last()?)?;
    let pounds: f64 = after
        .trim_start_matches(|c: char| c.is_alphabetic() && c != 'l' || c == ' ')
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()
        .and_then(parse)
        .unwrap_or(0.0);
    let kg = kilograms(stones * 14.0 + pounds);

    is_body_weight(kg).then(|| round2(kg))
}

/// A body weight to type, in the Member's units.
pub fn example(units: Units) -> &'static str {
    match units {
        Units::Metric => "62.3",
        Units::Imperial => "137.4",
        Units::Stone => "9 st 11",
    }
}

pub(super) fn round2(kg: f64) -> f64 {
    (kg * 100.0).round() / 100.0
}

/// Records the Weigh-in and its Activity item together, then describes it as text and a Weigh-in Card.
/// Earlier when the Member says so, like "yesterday 62.1", or picked a time in the composer.
pub async fn record(member: &User, message_id: i64, weight_kg: f64, when: day::When) -> laravel::Result<Reply> {
    let now = laravel::now().timestamp();
    let Some(weighed_at) = when.moment(now, &member.time_zone)? else {
        return Ok(Reply::new(day::TOO_FAR_BACK));
    };
    let today = day::of(now, &member.time_zone)?;

    let (weigh_in, activity) = db::transaction(async |_tx| {
        let weigh_in = create!(WeighIn {
            user_id: member.id,
            weight_kg,
            weighed_at,
        })
        .await?;
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(message_id),
            subject_type: Subject::WeighIn,
            subject_id: weigh_in.id,
            summary: format!("Weigh-in {}", member.units.body_weight(weight_kg)),
        })
        .await?;

        Ok((weigh_in, activity))
    })
    .await?;

    let card = WeighInCard {
        activity_id: activity.id,
        weight_kg,
        weighed_at,
        time: day::clock(weighed_at, &member.time_zone)?,
        day: day::of(weighed_at, &member.time_zone)?,
        average_7d: average_7d(member.id, weighed_at).await?,
        change_week: change_week(&weigh_in).await?,
        at: None,
        undone: false,
    };

    let backdated = card.day != today;
    let mut text = text(&card, member, backdated)?;
    if backdated {
        text.push_str(&format!(" It counts for {}.", day::label(card.day, today)));
    }

    Ok(Reply::new(text).card(Card::WeighIn(card)))
}

fn text(card: &WeighInCard, member: &User, backdated: bool) -> laravel::Result<String> {
    let mut text = format!("Logged {}.", member.units.body_weight(card.weight_kg));
    if let Some(change) = card.change_week {
        text.push_str(&format!(" That's {} this week.", member.units.change(change)));
        if !backdated {
            text.push_str(if change > 0.0 {
                " Heading the right way, keep it rolling."
            } else {
                " The scale isn't moving up yet; about 200 kcal more a day usually gets it going."
            });
        }
    }
    if !backdated && card.day != card.weighed_at.in_tz(&member.time_zone)?.date() {
        text.push_str(&format!(
            " It's before 4 AM, so it counts for {}.",
            card.day.strftime("%A")
        ));
    }

    Ok(text)
}

async fn average_7d(member_id: i64, at: Timestamp) -> laravel::Result<f64> {
    let week = WeighIn::query()
        .filter(WeighIn::user_id.eq(member_id))
        .filter(WeighIn::weighed_at.gt(at.minus(7.days())))
        .filter(WeighIn::weighed_at.le(at))
        .get()
        .await?;
    let total: f64 = week.iter().map(|weigh_in| weigh_in.weight_kg).sum();

    Ok(total / week.len().max(1) as f64)
}

/// The change against the last Weigh-in from a week or more ago, or against the first one when the Member is newer.
async fn change_week(weigh_in: &WeighIn) -> laravel::Result<Option<f64>> {
    let week_ago = WeighIn::query()
        .filter(WeighIn::user_id.eq(weigh_in.user_id))
        .filter(WeighIn::weighed_at.le(weigh_in.weighed_at.minus(7.days())))
        .order_by(WeighIn::weighed_at.desc())
        .first()
        .await?;
    let baseline = match week_ago {
        Some(baseline) => Some(baseline),
        None => {
            WeighIn::query()
                .filter(WeighIn::user_id.eq(weigh_in.user_id))
                .filter(WeighIn::id.ne(weigh_in.id))
                .order_by(WeighIn::weighed_at.asc())
                .first()
                .await?
        }
    };

    Ok(baseline.map(|baseline| round1(weigh_in.weight_kg - baseline.weight_kg)))
}

fn parse(number: &str) -> Option<f64> {
    let number = number.trim_matches(['.', ',']);
    if number.is_empty() {
        return None;
    }

    number.replace(',', ".").parse().ok()
}

pub(super) fn is_body_weight(kg: f64) -> bool {
    (LIGHTEST_KG..=HEAVIEST_KG).contains(&kg)
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_weights_need_no_model() {
        assert!(is_bare("62.3"));
        assert!(is_bare(" 62,3 kg "));
        assert!(is_bare("62.3kg"));
        assert!(!is_bare("62.3 after breakfast"));
        assert!(!is_bare("12"));
        assert!(!is_bare("bench 80"));
        assert!(is_bare("137.4 lb"));
        assert!(is_bare("137"));
    }

    #[test]
    fn the_first_body_weight_in_a_sentence_is_found() {
        assert_eq!(find("weighed 61,8 this morning", Units::Metric), Some(61.8));
        assert_eq!(find("2 coffees, then 62.4kg", Units::Metric), Some(62.4));
        assert_eq!(find("no number here", Units::Metric), None);
    }

    #[test]
    fn numbers_are_read_in_the_members_units() {
        assert_eq!(find("137.4", Units::Imperial), Some(62.32));
        assert_eq!(find("62.3 kg", Units::Imperial), Some(62.3));
        assert_eq!(find("137 lb", Units::Metric), Some(62.14));
        assert_eq!(find("9 st 11", Units::Stone), Some(62.14));
        assert_eq!(find("9st 11lb this morning", Units::Metric), Some(62.14));
        assert_eq!(find("9.8", Units::Stone), Some(62.23));
    }
}

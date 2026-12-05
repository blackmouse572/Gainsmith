use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};

use super::Reply;
use crate::day;
use crate::models::{Activity, Card, Subject, User, WeighIn, WeighInCard};

const LIGHTEST_KG: f64 = 30.0;
const HEAVIEST_KG: f64 = 250.0;

/// "62.3", "62,3" or "62.3 kg" and nothing else, so plain matching can log it without a model.
pub fn is_bare(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    let number = text.strip_suffix("kg").unwrap_or(&text).trim();

    number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') && parse(number).is_some_and(is_body_weight)
}

/// The first number in the text that could be a body weight, in kg.
pub fn find(text: &str) -> Option<f64> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .filter_map(parse)
        .find(|kg| is_body_weight(*kg))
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
            summary: format!("Weigh-in {} kg", kg(weight_kg)),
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
    let mut text = text(&card, &member.time_zone, backdated)?;
    if backdated {
        text.push_str(&format!(" It counts for {}.", day::label(card.day, today)));
    }

    Ok(Reply::new(text).card(Card::WeighIn(card)))
}

fn text(card: &WeighInCard, time_zone: &str, backdated: bool) -> laravel::Result<String> {
    let mut text = format!("Logged {} kg.", kg(card.weight_kg));
    if let Some(change) = card.change_week {
        text.push_str(&format!(" That's {} kg this week.", signed_kg(change)));
    }
    if !backdated && card.day != card.weighed_at.in_tz(time_zone)?.date() {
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

fn is_body_weight(kg: f64) -> bool {
    (LIGHTEST_KG..=HEAVIEST_KG).contains(&kg)
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn kg(value: f64) -> String {
    let rounded = round1(value);
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

fn signed_kg(value: f64) -> String {
    if value > 0.0 {
        format!("+{}", kg(value))
    } else {
        kg(value)
    }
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
    }

    #[test]
    fn the_first_body_weight_in_a_sentence_is_found() {
        assert_eq!(find("weighed 61,8 this morning"), Some(61.8));
        assert_eq!(find("2 coffees, then 62.4kg"), Some(62.4));
        assert_eq!(find("no number here"), None);
    }
}

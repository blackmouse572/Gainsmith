//! A Member's Day runs from 4:00 AM to 4:00 AM in their time zone, so a late dinner counts for the day it belongs to.

use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};

const STARTS_AT_HOUR: i64 = 4;

/// The Day an instant belongs to, in the Member's time zone.
pub fn of(at: Timestamp, time_zone: &str) -> laravel::Result<civil::Date> {
    Ok(at.in_tz(time_zone)?.minus(STARTS_AT_HOUR.hours()).date())
}

/// "06:52", the local time of day the Member sees on Cards.
pub fn clock(at: Timestamp, time_zone: &str) -> laravel::Result<String> {
    Ok(at.in_tz(time_zone)?.strftime("%H:%M").to_string())
}

/// The instant a Day begins: 4:00 AM on that date in the Member's time zone.
pub fn starts_at(day: civil::Date, time_zone: &str) -> laravel::Result<Timestamp> {
    Ok(day.at(STARTS_AT_HOUR as i8, 0, 0, 0).in_tz(time_zone)?.timestamp())
}

/// Entries can be backdated this many Days, and no further.
pub const MOST_DAYS_BACK: i64 = 7;

/// What the agent says when an Entry is older than [`MOST_DAYS_BACK`].
pub const TOO_FAR_BACK: &str = "I can only log up to 7 days back, so I didn't save that. \
Anything older stays out of your Days and your Progress.";

/// "yesterday", "hôm qua", "3 days ago" or "3 ngày trước": how many Days back the Member says something happened.
pub fn days_back(text: &str) -> Option<i64> {
    let text = text.to_lowercase();
    if text.contains("hôm qua") || text.contains("yesterday") {
        return Some(1);
    }

    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(3).find_map(|window| match window {
        [count, "days" | "day", "ago"] | [count, "ngày", "trước"] => count.parse().ok(),
        _ => None,
    })
}

/// "today", "yesterday", or the weekday ("Monday") for the Days before that.
pub fn label(day: civil::Date, today: civil::Date) -> String {
    match (today - day).get_days() {
        0 => "today".into(),
        1 => "yesterday".into(),
        _ => day.strftime("%A").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_say_how_many_days_back() {
        assert_eq!(days_back("yesterday I weighed 62.1"), Some(1));
        assert_eq!(days_back("hôm qua 61,8"), Some(1));
        assert_eq!(days_back("62.4 two days ago"), None);
        assert_eq!(days_back("62.4, 3 days ago"), Some(3));
        assert_eq!(days_back("10 ngày trước 60kg"), Some(10));
        assert_eq!(days_back("62.3"), None);
    }

    #[test]
    fn days_read_as_words() {
        let today = civil::date(2026, 12, 2);

        assert_eq!(label(today, today), "today");
        assert_eq!(label(civil::date(2026, 12, 1), today), "yesterday");
        assert_eq!(label(civil::date(2026, 11, 30), today), "Monday");
    }
}

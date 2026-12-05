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

/// Entries can be backdated, or moved, this many Days, and no further.
pub const MOST_DAYS_BACK: i64 = 30;

/// What the agent says when an Entry is older than [`MOST_DAYS_BACK`].
pub const TOO_FAR_BACK: &str = "I can only log up to 30 days back, so I didn't save that. \
Anything older stays out of your Days and your Progress.";

/// When an Entry happened, as the Member said it or picked it in the composer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct When {
    /// How many Days back: 0 for today.
    pub days_back: i64,
    /// The local time of day the Member named, like 07:30.
    pub clock: Option<civil::Time>,
    /// The exact moment the Member picked, which wins over the other two.
    pub picked: Option<Timestamp>,
}

impl When {
    pub fn days_back(days_back: i64) -> Self {
        Self {
            days_back: days_back.max(0),
            ..Self::default()
        }
    }

    pub fn at_clock(mut self, clock: Option<civil::Time>) -> Self {
        self.clock = clock;
        self
    }

    /// The composer's pick, when the Member made one, overrides what the words say.
    pub fn picked(mut self, picked: Option<Timestamp>) -> Self {
        self.picked = picked.or(self.picked);
        self
    }

    /// The Member gave a time of day, so the Entry shouldn't be moved to a usual one.
    pub fn has_time(&self) -> bool {
        self.picked.is_some() || self.clock.is_some()
    }

    /// The instant the Entry happened, never later than now. `None` when it is more than [`MOST_DAYS_BACK`]
    /// Days ago.
    pub fn moment(&self, now: Timestamp, time_zone: &str) -> laravel::Result<Option<Timestamp>> {
        let today = of(now, time_zone)?;
        let at = match (self.picked, self.clock) {
            (Some(picked), _) => picked,
            (None, Some(clock)) => on(today.checked_sub(self.days_back.days())?, clock, time_zone)?,
            (None, None) => now.minus(self.days_back.days()),
        };
        let at = at.min(now);

        Ok(((today - of(at, time_zone)?).get_days() as i64 <= MOST_DAYS_BACK).then_some(at))
    }
}

/// The instant a local time falls at within a Day, where times before 4:00 AM belong to the night after.
pub fn on(day: civil::Date, clock: civil::Time, time_zone: &str) -> laravel::Result<Timestamp> {
    let date = if (clock.hour() as i64) < STARTS_AT_HOUR {
        day.tomorrow()?
    } else {
        day
    };

    Ok(date.to_datetime(clock).in_tz(time_zone)?.timestamp())
}

/// "07:30", "7:30", "7h", "7h30", "7 giờ", "7am" or "8 giờ tối": the time of day a message names, if any.
pub fn clock_in(text: &str) -> Option<civil::Time> {
    let text = text.to_lowercase().replace("giờ", "h");
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| matches!(c, ',' | '.' | '(' | ')' | '!' | '?')))
        .collect();

    words.iter().enumerate().find_map(|(index, word)| {
        let after = &words[index + 1..words.len().min(index + 3)];
        let (number, suffix) = word.split_at(word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len()));
        let hour: i8 = number.parse().ok()?;
        let minute: i8 = match suffix {
            "" if after.first().is_some_and(|next| matches!(*next, "am" | "pm" | "h")) => 0,
            "am" | "pm" | "h" => 0,
            _ if suffix.starts_with(':') && matches!(suffix.get(3..), Some("" | "am" | "pm")) => {
                suffix.get(1..3)?.parse().ok()?
            }
            _ if suffix.starts_with('h') => suffix[1..].parse().ok()?,
            _ => return None,
        };
        let said = |marks: &[&str]| marks.iter().any(|mark| suffix.ends_with(mark) || after.contains(mark));
        let hour = if said(&["pm", "tối", "chiều"]) && hour < 12 {
            hour + 12
        } else if said(&["am", "sáng"]) && hour == 12 {
            0
        } else {
            hour
        };

        civil::Time::new(hour, minute, 0, 0).ok()
    })
}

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

/// "today", "yesterday", the weekday ("Monday") within the week, and the date ("Monday 9 November") before that.
pub fn label(day: civil::Date, today: civil::Date) -> String {
    match (today - day).get_days() {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=6 => day.strftime("%A").to_string(),
        _ => day.strftime("%A %-d %B").to_string(),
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
    fn members_name_a_time_of_day() {
        let at = |hour, minute| Some(civil::time(hour, minute, 0, 0));

        assert_eq!(clock_in("62.1 at 07:30"), at(7, 30));
        assert_eq!(clock_in("hôm qua 7h30 cân 61,8"), at(7, 30));
        assert_eq!(clock_in("lúc 8 giờ tối"), at(20, 0));
        assert_eq!(clock_in("7pm yesterday"), at(19, 0));
        assert_eq!(clock_in("dinner at 7:30pm"), at(19, 30));
        assert_eq!(clock_in("62.3"), None);
        assert_eq!(clock_in("bench 80x8x3"), None);
    }

    #[test]
    fn times_before_four_belong_to_the_night_before() -> laravel::Result<()> {
        let day = civil::date(2026, 12, 2);

        assert_eq!(
            on(day, civil::time(1, 30, 0, 0), "UTC")?,
            "2026-12-03T01:30:00Z".parse::<Timestamp>()?
        );
        assert_eq!(
            on(day, civil::time(7, 0, 0, 0), "UTC")?,
            "2026-12-02T07:00:00Z".parse::<Timestamp>()?
        );
        Ok(())
    }

    #[test]
    fn a_moment_is_never_later_than_now_or_older_than_the_limit() -> laravel::Result<()> {
        let now: Timestamp = "2026-12-05T10:00:00Z".parse()?;

        let tonight = When::days_back(0).at_clock(Some(civil::time(20, 0, 0, 0)));
        assert_eq!(tonight.moment(now, "UTC")?, Some(now));

        let yesterday = When::days_back(1).at_clock(Some(civil::time(7, 30, 0, 0)));
        assert_eq!(yesterday.moment(now, "UTC")?, Some("2026-12-04T07:30:00Z".parse()?));

        assert_eq!(When::days_back(MOST_DAYS_BACK + 1).moment(now, "UTC")?, None);
        Ok(())
    }

    #[test]
    fn days_read_as_words() {
        let today = civil::date(2026, 12, 2);

        assert_eq!(label(today, today), "today");
        assert_eq!(label(civil::date(2026, 12, 1), today), "yesterday");
        assert_eq!(label(civil::date(2026, 11, 30), today), "Monday");
    }
}

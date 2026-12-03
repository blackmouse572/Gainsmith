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

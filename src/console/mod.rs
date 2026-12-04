mod evaluate;
mod inspire;

use laravel::schedule::{self, Schedule};
use laravel::time::ToSpan;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Locks must outlive one process and be seen by every instance, which the in-memory default cache is not.
    schedule.use_cache("database");

    schedule.command("inspire").hourly();
    schedule
        .call(crate::check_ins::post_due)
        .name("check-ins")
        .every_minute()
        .without_overlapping_for(10.minutes())
        .on_one_runner();
}

mod evaluate;
mod inspire;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(crate::check_ins::post_due)
        .name("check-ins")
        .every_minute();
}

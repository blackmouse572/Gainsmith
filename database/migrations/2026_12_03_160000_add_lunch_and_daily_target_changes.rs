use laravel::db::AnyTransaction;

// The Lunch nudge Check-in, and the "daily_target" intent for changing the Daily Target from the Thread.
// Later rebuilds of either enum must keep every value listed here.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table
                .enumeration(
                    "intent",
                    [
                        "weigh_in",
                        "meal",
                        "workout",
                        "correction",
                        "today",
                        "check_in",
                        "question",
                        "small_talk",
                        "training_plan",
                        "planned_day",
                        "suggestion",
                        "daily_target",
                    ],
                )
                .nullable()
                .change();
        })
        .await?;

    tx.schema()
        .alter("check_ins", |table| {
            table
                .enumeration("kind", ["weigh_in", "evening", "reminder", "pace", "weekly_review", "lunch"])
                .change();
        })
        .await
}

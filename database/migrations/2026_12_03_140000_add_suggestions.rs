use laravel::db::AnyTransaction;

// Suggestions add the "suggestion" intent and the afternoon pace Check-in.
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
                    ],
                )
                .nullable()
                .change();
        })
        .await?;

    tx.schema()
        .alter("check_ins", |table| {
            table
                .enumeration("kind", ["weigh_in", "evening", "reminder", "pace"])
                .change();
        })
        .await
}

use laravel::db::AnyTransaction;

// Check-ins added "check_in" on their own branch, and a later merged migration rebuilt the column without it.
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
                    ],
                )
                .nullable()
                .change();
        })
        .await
}

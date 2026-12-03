use laravel::db::AnyTransaction;

// Meals added "today" and the Training Plan added its intents on separate branches; whichever ran last dropped the
// other's values.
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

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("activities", |table| {
            table
                .enumeration("subject_type", ["weigh_in", "meal", "workout", "memory", "daily_target"])
                .change();
            table.enumeration("action", ["added", "changed", "removed"]).default("added");
            table.json("before").nullable();
        })
        .await
}

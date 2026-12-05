use laravel::db::AnyTransaction;

/// An Exercise the Member named without its sets is kept as one row with no reps, until they tell us.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workout_sets", |table| {
            table.integer("reps").nullable().change();
        })
        .await
}

use laravel::db::AnyTransaction;

// Meals and Workouts each widened `subject_type` on their own branch; whichever ran last dropped the other's value.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("activities", |table| {
            table.enumeration("subject_type", ["weigh_in", "meal", "workout"]).change();
        })
        .await
}

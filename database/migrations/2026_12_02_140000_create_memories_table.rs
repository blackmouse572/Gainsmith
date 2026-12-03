use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("memories", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("text");
            table.enumeration("source", ["onboarding", "thread", "context"]);
            table.timestamps();

            table.index(["user_id", "source"]);
        })
        .await
}

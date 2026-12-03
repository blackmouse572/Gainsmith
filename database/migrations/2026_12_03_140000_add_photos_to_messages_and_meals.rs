use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table.string("photo_path").nullable();
        })
        .await?;

    tx.schema()
        .alter("meals", |table| {
            table.string("photo_path").nullable();
            table.string("follow_up").nullable();
            table.timestamp("follow_up_closed_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("food_items", |table| {
            table.boolean("low_confidence").default(false);
        })
        .await
}

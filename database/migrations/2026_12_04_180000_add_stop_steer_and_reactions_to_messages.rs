use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table
                .enumeration("status", ["pending", "done", "failed", "stopped"])
                .change();
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table.foreign_id("steers_id").nullable().references("messages").null_on_delete();
            table.string("reaction").nullable();
        })
        .await
}

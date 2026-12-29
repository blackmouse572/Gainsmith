use laravel::db::AnyTransaction;

/// The key an iPhone Shortcut sends messages with, one per Member. Only its hash is kept.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shortcut_keys", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("key_hash").unique();
            table.string("key_last4");
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ai_connections", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.enumeration("provider", ["open_router", "deep_seek"]);
            table.text("api_key");
            table.string("key_last4");
            table.string("decision_model").nullable();
            table.string("main_model").nullable();
            table.timestamp("checked_at").nullable();
            table.timestamps();
        })
        .await
}

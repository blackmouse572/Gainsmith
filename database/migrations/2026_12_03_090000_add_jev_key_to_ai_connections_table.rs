use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("ai_connections", |table| {
            table.text("jev_key").nullable();
            table.string("jev_key_last4").nullable();
        })
        .await
}

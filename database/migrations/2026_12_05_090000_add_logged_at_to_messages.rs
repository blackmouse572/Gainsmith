use laravel::db::AnyTransaction;

/// The moment the Member picked in the composer for what the message logs, when it isn't now.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("messages", |table| {
            table.timestamp("logged_at").nullable();
        })
        .await
}

use laravel::db::AnyTransaction;

/// Settings › Preferences: routes small talk and questions to the conversation agent (ADR 0004). Off until the
/// Member opts in.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.boolean("converses").default(false);
        })
        .await
}

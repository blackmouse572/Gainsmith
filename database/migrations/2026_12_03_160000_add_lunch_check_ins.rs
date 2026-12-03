use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("check_ins", |table| {
            table
                .enumeration("kind", ["weigh_in", "evening", "reminder", "pace", "weekly_review", "lunch"])
                .change();
        })
        .await
}

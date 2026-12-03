use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ai_usage", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.enumeration("provider", ["open_router", "deep_seek"]);
            table.string("model");
            table.enumeration("purpose", ["message", "meal_photo", "check_in"]);
            table.big_integer("input_tokens");
            table.big_integer("output_tokens");
            table.double("cost").nullable();
            table.timestamps();

            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table.boolean("awaiting_key").default(false);
        })
        .await
}

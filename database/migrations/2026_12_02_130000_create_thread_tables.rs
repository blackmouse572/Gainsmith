use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("messages", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("author", ["member", "agent"]);
            table.text("text");
            table.enumeration("status", ["pending", "done", "failed"]);
            table.foreign_id("reply_to_id").nullable().references("messages").null_on_delete();
            table
                .enumeration("intent", ["weigh_in", "meal", "workout", "correction", "question", "small_talk"])
                .nullable();
            table.foreign_id("about_id").nullable().references("messages").null_on_delete();
            table.json("cards").default("[]");
            table.timestamps();

            table.index(["user_id", "id"]);
        })
        .await?;

    tx.schema()
        .create("activities", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.enumeration("subject_type", ["weigh_in"]);
            table.big_integer("subject_id");
            table.string("summary");
            table.timestamp("undone_at").nullable();
            table.timestamps();

            table.index(["user_id", "id"]);
        })
        .await
}

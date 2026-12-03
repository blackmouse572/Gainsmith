use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("check_ins", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("kind", ["weigh_in", "evening", "reminder"]);
            table.text("text").nullable();
            table.time("time");
            table.enumeration("repeats", ["once", "daily", "weekly"]);
            table.integer("weekday").nullable();
            table.boolean("enabled").default(true);
            table.boolean("confirmed").default(true);
            table.timestamp("due_at");
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.timestamps();

            table.index(["enabled", "due_at"]);
            table.index(["user_id", "kind"]);
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.time("quiet_from").default("22:00:00");
            table.time("quiet_until").default("07:00:00");
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table
                .enumeration(
                    "intent",
                    ["weigh_in", "meal", "workout", "correction", "check_in", "question", "small_talk"],
                )
                .nullable()
                .change();
        })
        .await
}

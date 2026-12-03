use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("training_plans", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.enumeration("source", ["text", "photo"]);
            table.string("photo_path").nullable();
            table.timestamp("confirmed_at").nullable();
            table.timestamp("replaced_at").nullable();
            table.timestamps();

            table.index(["user_id", "confirmed_at"]);
        })
        .await?;

    tx.schema()
        .create("planned_days", |table| {
            table.id();
            table.foreign_id("training_plan_id").constrained().cascade_on_delete();
            table.integer("weekday");
            table.string("name");
            table.integer("position");
            table.timestamps();

            table.index(["training_plan_id", "weekday"]);
        })
        .await?;

    tx.schema()
        .create("planned_exercises", |table| {
            table.id();
            table.foreign_id("planned_day_id").constrained().cascade_on_delete();
            table.string("name");
            table.integer("sets");
            table.integer("reps");
            table.double("weight_kg").nullable();
            table.integer("position");
            table.timestamps();

            table.index(["planned_day_id", "position"]);
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table
                .enumeration(
                    "intent",
                    [
                        "weigh_in",
                        "meal",
                        "workout",
                        "correction",
                        "question",
                        "small_talk",
                        "training_plan",
                        "planned_day",
                    ],
                )
                .nullable()
                .change();
        })
        .await
}

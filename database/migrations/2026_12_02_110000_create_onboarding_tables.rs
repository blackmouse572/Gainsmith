use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("time_zone").default("Asia/Ho_Chi_Minh");
        })
        .await?;

    tx.schema()
        .create("body_stats", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.enumeration("sex", ["male", "female", "unspecified"]);
            table.integer("age");
            table.double("height_cm");
            table.double("goal_weight_kg");
            table.integer("training_days");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("weigh_ins", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.double("weight_kg");
            table.timestamp("weighed_at");
            table.timestamps();

            table.index(["user_id", "weighed_at"]);
        })
        .await?;

    tx.schema()
        .create("daily_targets", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("calories");
            table.integer("protein_g");
            table.enumeration("source", ["calculated", "adjusted", "pt"]);
            table.timestamps();

            table.index(["user_id", "source"]);
        })
        .await
}

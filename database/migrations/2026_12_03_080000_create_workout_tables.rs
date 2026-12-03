use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("exercises", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.timestamps();

            table.index(["user_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("exercise_aliases", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("exercise_id").constrained().cascade_on_delete();
            table.string("alias");
            table.timestamps();

            table.unique(["user_id", "alias"]);
        })
        .await?;

    tx.schema()
        .create("workouts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.text("note").nullable();
            table.big_integer("planned_day_id").nullable();
            table.timestamp("performed_at");
            table.timestamps();

            table.index(["user_id", "performed_at"]);
        })
        .await?;

    tx.schema()
        .create("workout_sets", |table| {
            table.id();
            table.foreign_id("workout_id").constrained().cascade_on_delete();
            table.foreign_id("exercise_id").constrained().cascade_on_delete();
            table.integer("position");
            table.double("weight_kg").nullable();
            table.integer("reps");
            table.timestamps();

            table.index(["exercise_id"]);
        })
        .await?;

    tx.schema()
        .alter("activities", |table| {
            table.enumeration("subject_type", ["weigh_in", "meal", "workout"]).change();
        })
        .await
}

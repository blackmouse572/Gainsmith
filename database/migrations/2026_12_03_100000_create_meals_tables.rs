use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("meals", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.enumeration("slot", ["breakfast", "lunch", "dinner", "snack"]);
            table.timestamp("eaten_at");
            table.date("day");
            table.timestamps();

            table.index(["user_id", "day"]);
        })
        .await?;

    tx.schema()
        .create("food_items", |table| {
            table.id();
            table.foreign_id("meal_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("amount");
            table.integer("calories");
            table.double("protein_g");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("activities", |table| {
            table.enumeration("subject_type", ["weigh_in", "meal"]).change();
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table
                .enumeration(
                    "intent",
                    ["weigh_in", "meal", "workout", "correction", "today", "question", "small_talk"],
                )
                .nullable()
                .change();
        })
        .await
}

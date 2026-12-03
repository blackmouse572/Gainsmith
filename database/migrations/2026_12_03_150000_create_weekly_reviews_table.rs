use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("weekly_reviews", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("message_id").nullable().references("messages").null_on_delete();
            table.integer("week");
            table.date("starts_on");
            table.date("ends_on");
            table.enumeration("status", ["on_track", "off_track", "too_early"]);
            table.double("average_kg").nullable();
            table.double("change_kg").nullable();
            table.integer("logged_days");
            table.integer("average_calories");
            table.integer("average_protein_g");
            table.integer("target_calories");
            table.integer("target_protein_g");
            table.integer("workouts");
            table.integer("planned_workouts").nullable();
            table.integer("proposed_calories").nullable();
            table.enumeration("proposal", ["pending", "applied", "kept"]).nullable();
            table.foreign_id("activity_id").nullable().references("activities").null_on_delete();
            table.timestamps();

            table.index(["user_id", "ends_on"]);
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.boolean("suggests_targets").default(true);
        })
        .await?;

    tx.schema()
        .alter("check_ins", |table| {
            table
                .enumeration("kind", ["weigh_in", "evening", "reminder", "pace", "weekly_review"])
                .change();
        })
        .await?;

    // Ticket 09 widens this too (adding `memory`); listing every value keeps either merge order safe.
    tx.schema()
        .alter("activities", |table| {
            table
                .enumeration("subject_type", ["weigh_in", "meal", "workout", "memory", "daily_target"])
                .change();
        })
        .await
}

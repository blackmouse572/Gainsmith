use laravel::db::AnyTransaction;

// Settings › Preferences: how numbers, words and colours show up, what the coach may do on its own, and the
// Member's coaching instructions.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.enumeration("units", ["metric", "imperial", "stone"]).default("metric");
            table.enumeration("language", ["en", "vi"]).default("en");
            table.enumeration("appearance", ["system", "light", "dark"]).default("system");
            table.enumeration("week_starts", ["monday", "saturday", "sunday"]).default("monday");
            table.boolean("reads_photos").default(true);
            table.boolean("asks_when_unsure").default(true);
            table.boolean("suggests_meals").default(true);
            table.boolean("remembers").default(true);
            table.boolean("edits_plan_from_chat").default(true);
            table.boolean("uses_instructions").default(true);
            table.text("about_me").default("");
            table.text("coach_style").default("");
        })
        .await
}

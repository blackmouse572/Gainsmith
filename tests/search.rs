mod support;

use app::models::{Exercise, Memory, MemorySource};
use laravel::model::create;
use laravel::testing::prelude::*;

use support::onboarded_member;

#[laravel::test]
async fn search_finds_the_members_own_exercises_and_memories(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    for (user_id, name) in [
        (member.id, "Bench press"),
        (member.id, "Squat"),
        (someone_else.id, "Bench dip"),
    ] {
        create!(Exercise { user_id, name }).await?;
    }
    create!(Memory {
        user_id: member.id,
        text: "Benches at 6 pm on weekdays",
        source: MemorySource::Context,
    })
    .await?;

    app.get("/search?q=bench")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_count_at("exercises", 1)
        .assert_json_path("exercises.0.text", "Bench press")
        .assert_json_count_at("memories", 1);

    app.get("/search?q=")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json_count_at("exercises", 0);

    app.get("/search?q=bench").await.assert_redirect_to("/login");

    Ok(())
}

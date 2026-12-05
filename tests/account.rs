mod support;

use app::models::{AiConnection, BodyStats, DailyTarget, FoodItem, Meal, Slot, User, WeighIn};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

use support::onboarded_member;

async fn owned_rows(member: &User) -> laravel::Result<usize> {
    let body_stats = BodyStats::query()
        .filter(BodyStats::user_id.eq(member.id))
        .count()
        .await?;
    let weigh_ins = WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await?;
    let daily_targets = DailyTarget::query()
        .filter(DailyTarget::user_id.eq(member.id))
        .count()
        .await?;
    let ai = AiConnection::of(member.id).await?.map_or(0, |_| 1);
    let mut thread = 0;
    for table in ["messages", "activities", "ai_usage"] {
        thread += db::table(table).filter(col("user_id").eq(member.id)).count().await?;
    }

    Ok((body_stats + weigh_ins + daily_targets + thread) as usize + ai)
}

/// A Thread message, the Activity item it logged and the AI usage it cost.
async fn post_in_the_thread(member: &User) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::table("messages")
        .insert(values! {
            user_id: member.id,
            author: "member",
            text: "58.9 this morning",
            status: "done",
            created_at: now,
            updated_at: now,
        })
        .await?;
    let message_id: i64 = db::table("messages")
        .filter(col("user_id").eq(member.id))
        .max("id")
        .await?
        .expect("a message");
    db::table("activities")
        .insert(values! {
            user_id: member.id,
            message_id: message_id,
            subject_type: "weigh_in",
            subject_id: 1,
            summary: "Weigh-in 58.9 kg",
            created_at: now,
            updated_at: now,
        })
        .await?;
    db::table("ai_usage")
        .insert(values! {
            user_id: member.id,
            message_id: message_id,
            provider: "open_router",
            model: "anthropic/claude-sonnet-4.5",
            purpose: "message",
            input_tokens: 900,
            output_tokens: 40,
            created_at: now,
            updated_at: now,
        })
        .await?;

    Ok(())
}

#[laravel::test]
async fn members_see_the_account_and_data_section(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    app.get("/settings/account")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Account")
        .equals("member.email", member.email.as_str());

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_removes_the_member_and_everything_they_own(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    post_in_the_thread(&member).await?;
    post_in_the_thread(&someone_else).await?;
    assert_eq!(owned_rows(&member).await?, 7);
    // A session on another device.
    db::table("sessions")
        .insert(values! {
            id: "phone-session",
            user_id: member.id,
            payload: "",
            last_activity: laravel::now().timestamp(),
        })
        .await?;

    app.delete("/settings/account")
        .acting_as(&member)
        .from("/settings/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_missing("users", json!({ "id": member.id })).await;
    app.assert_database_missing("sessions", json!({ "user_id": member.id }))
        .await;
    assert_eq!(owned_rows(&member).await?, 0);

    app.assert_database_has("users", json!({ "id": someone_else.id })).await;
    assert_eq!(owned_rows(&someone_else).await?, 7);

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_needs_the_members_password(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;

    for password in ["", "not-my-password"] {
        app.delete("/settings/account")
            .acting_as(&member)
            .from("/settings/account")
            .form([("password", password)])
            .await
            .assert_redirect_back_with_errors(&["password"]);
    }

    app.assert_database_has("users", json!({ "id": member.id })).await;
    assert_eq!(owned_rows(&member).await?, 4);

    Ok(())
}

async fn meal_with_photo(member: &User, path: Option<&str>) -> laravel::Result<Meal> {
    let now = laravel::now().timestamp();
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: now,
        day: now.in_tz(&member.time_zone)?.date(),
        photo_path: path.map(str::to_owned),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm tấm, sườn",
        amount: "1 plate",
        calories: 670,
        protein_g: 28.0,
    })
    .await?;
    if let Some(path) = path {
        storage::put(path, "jpeg bytes").await?;
    }

    Ok(meal)
}

#[laravel::test]
async fn members_change_their_name_and_email(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;

    app.put("/settings/account")
        .acting_as(&member)
        .from("/settings/account")
        .form([("name", "Linh Tran"), ("email", someone_else.email.as_str())])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.put("/settings/account")
        .acting_as(&member)
        .from("/settings/account")
        .form([("name", " Linh Tran "), ("email", "Linh@Example.com")])
        .await
        .assert_redirect_to("/settings/account");

    let member = User::find_or_fail(member.id).await?;
    assert_eq!(member.name, "Linh Tran");
    assert_eq!(member.email, "linh@example.com");

    Ok(())
}

#[laravel::test]
async fn the_section_lists_other_devices_and_signs_one_out(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    db::table("sessions")
        .insert(values! {
            id: "phone-session",
            user_id: member.id,
            user_agent: "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 Version/17.5 Mobile/15E148 Safari/604.1",
            payload: "",
            last_activity: laravel::now().timestamp(),
        })
        .await?;

    let page = app.get("/settings/account").acting_as(&member).await;
    let page = page.assert_ok().assert_inertia();
    page.has_count("devices", 1).equals("devices.0.name", "iPhone · Safari");
    let key = page
        .prop("devices.0.key")
        .and_then(|key| key.as_str())
        .expect("a key")
        .to_owned();
    assert_ne!(key, "phone-session", "the session id stays on the server");

    app.delete(format!("/settings/devices/{key}"))
        .acting_as(&member)
        .from("/settings/account")
        .await
        .assert_redirect_to("/settings/account");
    app.assert_database_missing("sessions", json!({ "id": "phone-session" }))
        .await;

    app.delete("/settings/devices/not-a-device")
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn signing_out_everywhere_needs_the_password_and_ends_other_sessions(app: Application) -> laravel::Result<()> {
    let member = onboarded_member().await?;
    db::table("sessions")
        .insert(values! {
            id: "laptop-session",
            user_id: member.id,
            payload: "",
            last_activity: laravel::now().timestamp(),
        })
        .await?;

    app.delete("/settings/devices")
        .acting_as(&member)
        .from("/settings/account")
        .form([("password", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["password"]);
    app.assert_database_has("sessions", json!({ "id": "laptop-session" }))
        .await;

    app.delete("/settings/devices")
        .acting_as(&member)
        .from("/settings/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/settings/account");
    app.assert_database_missing("sessions", json!({ "id": "laptop-session" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn deleting_meal_photos_keeps_the_meals(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let member = onboarded_member().await?;
    let path = format!("photos/{}/plate.jpg", member.id);
    let meal = meal_with_photo(&member, Some(&path)).await?;

    app.get("/settings/account")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("meal_photos", 1);

    app.delete("/settings/meal-photos")
        .acting_as(&member)
        .from("/settings/account")
        .await
        .assert_redirect_to("/settings/account");

    disk.assert_missing(&path).await;
    let meal = Meal::find_or_fail(meal.id).await?;
    assert_eq!(meal.photo_path, None);
    assert_eq!(meal.items().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_export_holds_csvs_and_meal_photos(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let member = onboarded_member().await?;
    let path = format!("photos/{}/plate.jpg", member.id);
    meal_with_photo(&member, Some(&path)).await?;

    app.get("/settings/export")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "gainsmith-");

    let bytes = app::export::zip_for(&member).await?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let mut names: Vec<String> = zip.file_names().map(str::to_owned).collect();
    names.sort();
    assert_eq!(names.len(), 5, "{names:?}");
    assert_eq!(
        [&names[0], &names[1], &names[3], &names[4]],
        ["meals.csv", "memories.csv", "weigh-ins.csv", "workouts.csv"]
    );
    assert!(
        names[2].starts_with("photos/") && names[2].ends_with("-plate.jpg"),
        "{names:?}"
    );

    let mut meals = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("meals.csv").expect("meals.csv"), &mut meals).expect("text");
    assert!(meals.starts_with("day,time,meal,food,amount,calories,protein_g,photo\r\n"));
    assert!(
        meals.contains(",Lunch,\"Cơm tấm, sườn\",1 plate,670,28,yes\r\n"),
        "{meals}"
    );

    let mut weigh_ins = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("weigh-ins.csv").expect("weigh-ins.csv"),
        &mut weigh_ins,
    )
    .expect("text");
    assert!(weigh_ins.lines().count() >= 2, "the onboarding Weigh-in: {weigh_ins}");

    Ok(())
}

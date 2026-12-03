mod support;

use app::models::{Exercise, FoodItem, Meal, Slot, User, WeighIn, Workout, WorkoutSet};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

use support::onboarded_member;

/// Ho Chi Minh City is UTC+7, the factory Member's time zone. Today is Friday 27 Nov 2026.
fn local(day: i8, hour: i8, minute: i8) -> Timestamp {
    civil::date(2026, 11, day)
        .at(hour, minute, 0, 0)
        .in_tz("Asia/Ho_Chi_Minh")
        .unwrap()
        .timestamp()
}

/// `onboarded_member` weighs in at 58.5 kg now, so travel first and that Weigh-in lands today.
async fn member_on_friday(app: &Application) -> laravel::Result<User> {
    app.travel_to(local(27, 12, 0));
    onboarded_member().await
}

async fn weigh_in(member: &User, weighed_at: Timestamp, weight_kg: f64) -> laravel::Result<()> {
    create!(WeighIn {
        user_id: member.id,
        weight_kg,
        weighed_at
    })
    .await?;
    Ok(())
}

async fn meal(member: &User, day: i8, calories: i64, protein_g: f64) -> laravel::Result<()> {
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: local(day, 12, 0),
        day: civil::date(2026, 11, day),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm tấm sườn",
        amount: "1 plate",
        calories,
        protein_g,
    })
    .await?;
    Ok(())
}

async fn workout(member: &User, day: i8, sets: &[(&Exercise, f64, i64)]) -> laravel::Result<()> {
    let workout = create!(Workout {
        user_id: member.id,
        message_id: None::<i64>,
        note: None::<String>,
        planned_day_id: None::<i64>,
        performed_at: local(day, 18, 0),
    })
    .await?;
    for (position, (exercise, weight_kg, reps)) in sets.iter().enumerate() {
        create!(WorkoutSet {
            workout_id: workout.id,
            exercise_id: exercise.id,
            position: position as i64,
            weight_kg: Some(*weight_kg),
            reps: *reps,
        })
        .await?;
    }
    Ok(())
}

#[laravel::test]
async fn the_seven_day_average_uses_days_that_start_at_4_am(app: Application) -> laravel::Result<()> {
    let member = member_on_friday(&app).await?;
    weigh_in(&member, local(20, 7, 0), 57.0).await?;
    weigh_in(&member, local(21, 7, 0), 57.9).await?;
    weigh_in(&member, local(23, 7, 0), 58.1).await?;
    // 3:30 AM on Wednesday is still Tuesday's Day.
    weigh_in(&member, local(25, 3, 30), 58.2).await?;
    weigh_in(&member, local(26, 7, 0), 58.3).await?;

    app.get("/progress")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Progress")
        .equals("progress.range", "month")
        .equals("progress.today", "2026-11-27")
        .has_count("progress.weight.days", 28)
        .equals("progress.weight.days.0.day", "2026-10-31")
        .equals("progress.weight.days.24.day", "2026-11-24")
        .equals("progress.weight.days.24.weight_kg", 58.2)
        .equals("progress.weight.days.25.weight_kg", json!(null))
        .equals("progress.weight.weigh_ins", 6)
        .equals("progress.weight.latest_kg", 58.5)
        // 21–27 Nov: (57.9 + 58.1 + 58.2 + 58.3 + 58.5) / 5. The 20th has left the window.
        .equals("progress.weight.average_kg", 58.2)
        .equals("progress.weight.week_change_kg", 1.2)
        .equals("progress.weight.goal_kg", 65.0);

    Ok(())
}

#[laravel::test]
async fn the_weekly_averages_leave_out_today_and_other_members(app: Application) -> laravel::Result<()> {
    let member = member_on_friday(&app).await?;
    let stranger = User::factory().create().await?;
    meal(&member, 23, 3000, 120.0).await?;
    meal(&member, 24, 1500, 60.0).await?;
    meal(&member, 24, 1000, 40.0).await?;
    meal(&member, 27, 900, 30.0).await?;
    meal(&stranger, 24, 5000, 300.0).await?;

    app.get("/progress?range=week")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("progress.range", "week")
        .has_count("progress.eating.bars", 7)
        .equals("progress.eating.bars.3.until", "2026-11-24")
        .equals("progress.eating.bars.3.kcal", 2500)
        .equals("progress.eating.bars.6.kcal", 900)
        .equals("progress.eating.bars.6.so_far", true)
        .equals("progress.eating.target_kcal", 2800)
        .equals("progress.eating.target_protein_g", 110)
        .equals(
            "progress.eating.week",
            json!({ "kcal": 2750, "protein_g": 110, "logged_days": 2, "days_on_target": 1 }),
        );

    Ok(())
}

#[laravel::test]
async fn each_exercise_shows_its_top_sets_and_personal_records(app: Application) -> laravel::Result<()> {
    let member = member_on_friday(&app).await?;
    let stranger = User::factory().create().await?;
    let bench = Exercise::create_named(member.id, "Bench press").await?;
    let squat = Exercise::create_named(member.id, "Squat").await?;
    let row = Exercise::create_named(stranger.id, "Row").await?;
    workout(&member, 1, &[(&squat, 80.0, 5)]).await?;
    workout(&member, 10, &[(&bench, 60.0, 8), (&bench, 62.5, 5)]).await?;
    workout(&member, 17, &[(&bench, 62.5, 6)]).await?;
    workout(&member, 24, &[(&bench, 65.0, 5), (&bench, 60.0, 8)]).await?;
    workout(&stranger, 24, &[(&row, 100.0, 5)]).await?;

    app.get("/progress")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("progress.strength", 2)
        .equals("progress.strength.0.name", "Bench press")
        .equals(
            "progress.strength.0.sessions",
            json!([
                { "day": "2026-11-10", "weight_kg": 62.5, "reps": 5, "record": false },
                { "day": "2026-11-17", "weight_kg": 62.5, "reps": 6, "record": true },
                { "day": "2026-11-24", "weight_kg": 65.0, "reps": 5, "record": true },
            ]),
        )
        .equals("progress.strength.0.best.weight_kg", 65.0)
        .equals("progress.strength.0.new_record", true)
        .equals("progress.strength.1.name", "Squat")
        .equals("progress.strength.1.new_record", false);

    // A week back only reaches Monday's bench session; the squat stays listed with its best.
    app.get("/progress?range=week")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("progress.strength.0.sessions", 1)
        .has_count("progress.strength.1.sessions", 0)
        .equals("progress.strength.1.best.weight_kg", 80.0);

    Ok(())
}

#[laravel::test]
async fn a_new_member_gets_empty_charts(app: Application) -> laravel::Result<()> {
    let member = member_on_friday(&app).await?;

    app.get("/progress?range=bogus")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("progress.range", "month")
        .equals("progress.weight.weigh_ins", 1)
        .equals("progress.weight.average_kg", json!(null))
        .each("progress.weight.days", |day| {
            day.equals("average_kg", json!(null)).etc()
        })
        .equals("progress.eating.week.logged_days", 0)
        .has_count("progress.strength", 0);

    Ok(())
}

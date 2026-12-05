mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, Provider, Role, Source, ToolCall};
use app::models::{
    Activity, AiConnection, DayDraft, Exercise, ExerciseTarget, FoodItem, Meal, Memory, MemorySource, Message,
    PlanDraft, PlanSource, Slot, TrainingPlan, User, WeighIn, Workout, WorkoutSet,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use support::onboarded_member;

/// 08:00 on Thursday 3 December in Ho Chi Minh City.
const NOW: &str = "2026-12-03T01:00:00Z";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// The decision model reads a question, then the main model calls one tool and answers.
fn answering(tool: &str, arguments: Value, answer: &str) -> FakeAi {
    FakeAi::new()
        .decides("question", 0.95)
        .replies(calling(tool, arguments))
        .replies(Generated {
            text: answer.into(),
            ..Generated::default()
        })
}

fn calling(tool: &str, arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: tool.into(),
            arguments,
        }],
        ..Generated::default()
    }
}

async fn weighed(member: &User, weight_kg: f64, at: &str) -> laravel::Result<()> {
    create!(WeighIn {
        user_id: member.id,
        weight_kg,
        weighed_at: at.parse::<Timestamp>()?,
    })
    .await?;

    Ok(())
}

/// Onboarded at NOW (58.5 kg), with earlier readings at 07:00 local time.
async fn member_with_history() -> laravel::Result<User> {
    let member = onboarded_member().await?;
    weighed(&member, 57.2, "2026-11-03T00:00:00Z").await?;
    weighed(&member, 58.0, "2026-11-26T00:00:00Z").await?;
    weighed(&member, 58.3, "2026-12-01T00:00:00Z").await?;

    Ok(member)
}

async fn ask(app: &Application, member: &User, question: &str) -> laravel::Result<Message> {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", question)])
        .await
        .assert_redirect_to("/");

    let asked = Message::first_where(Message::text.eq(question))
        .await?
        .expect("question");
    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("answer"))
}

/// What the data tools returned, as the main model saw it in its last generation.
fn tool_results(ai: &FakeAi) -> Vec<Value> {
    let generations = ai.generations();
    let last = generations.last().expect("a generation");

    last.messages
        .iter()
        .filter(|message| message.role == Role::Tool)
        .map(|message| serde_json::from_str(&message.text).expect("tool results are JSON"))
        .collect()
}

#[laravel::test]
async fn a_past_weight_comes_from_the_nearest_weigh_in(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_in_near",
            json!({ "day": "2026-11-04" }),
            "A month ago, on 3 Nov, you weighed 57.2 kg.",
        ),
    );
    let member = member_with_history().await?;
    create!(Memory {
        user_id: member.id,
        text: "PT says weigh in before breakfast",
        source: MemorySource::Thread,
    })
    .await?;

    let answer = ask(&app, &member, "what did I weigh a month ago?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({
            "found": true,
            "asked_day": "2026-11-04",
            "reading": { "day": "2026-11-03", "time": "07:00", "kg": 57.2 },
            "days_away": 1,
        })]
    );
    assert_eq!(answer.text, "A month ago, on 3 Nov, you weighed 57.2 kg.");
    assert!(answer.cards.0.is_empty());

    let first = &ai.generations()[0];
    assert!(first.system.contains("Today is Thursday 2026-12-03"));
    assert!(first.system.contains("- PT says weigh in before breakfast"));
    assert!(first.tools.iter().any(|tool| tool.name == "weigh_ins"));

    Ok(())
}

#[laravel::test]
async fn averages_and_bests_match_the_stored_weigh_ins(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-11-26", "to": "2026-12-03" }),
            "You averaged 58.3 kg this past week.",
        ),
    );
    let member = member_with_history().await?;

    ask(&app, &member, "what's my average weight this week?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 3);
    assert_eq!(result["average_kg"], 58.3);
    assert_eq!(result["lightest"]["kg"], 58.0);
    assert_eq!(
        result["heaviest"],
        json!({ "day": "2026-12-03", "time": "08:00", "kg": 58.5 })
    );
    assert_eq!(result["change_kg"], 0.5);
    assert_eq!(result["readings"].as_array().map(Vec::len), Some(3));

    Ok(())
}

#[laravel::test]
async fn without_matching_weigh_ins_the_tools_say_so(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-10-01", "to": "2026-10-31" }),
            "I don't have any Weigh-ins from October.",
        ),
    );
    let member = member_with_history().await?;

    let answer = ask(&app, &member, "what did I weigh in October?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({ "count": 0, "note": "No Weigh-ins in this range." })]
    );
    assert_eq!(answer.text, "I don't have any Weigh-ins from October.");
    assert!(ai.generations()[0].system.contains("never estimate, guess or invent"));

    Ok(())
}

#[laravel::test]
async fn a_member_with_no_weigh_ins_gets_nothing_to_go_on(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_in_near",
            json!({ "day": "2026-11-03" }),
            "No Weigh-ins logged yet.",
        ),
    );
    let member = onboarded_member().await?;
    WeighIn::query().filter(WeighIn::user_id.eq(member.id)).delete().await?;

    ask(&app, &member, "what did I weigh a month ago?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({ "found": false, "note": "The Member has no Weigh-ins yet." })]
    );

    Ok(())
}

#[laravel::test]
async fn the_tools_read_only_the_asking_members_weigh_ins(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(&app, answering("weigh_ins", json!({}), "Your heaviest was 58.5 kg."));
    let member = member_with_history().await?;
    let stranger = onboarded_member().await?;
    weighed(&stranger, 91.4, "2026-11-20T00:00:00Z").await?;

    ask(&app, &member, "what's the most I've ever weighed?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 4);
    assert_eq!(result["heaviest"]["kg"], 58.5);
    assert_eq!(result["lightest"]["kg"], 57.2);

    Ok(())
}

#[laravel::test]
async fn questions_never_change_anything(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.95)
            .replies(calling("weigh_ins", json!({})))
            .replies(calling("weigh_in_near", json!({ "day": "2026-12-01" })))
            .replies(Generated {
                text: "You weighed 58.3 kg on Tuesday.".into(),
                ..Generated::default()
            }),
    );
    let member = member_with_history().await?;
    let weigh_ins = WeighIn::query().count().await?;

    let answer = ask(&app, &member, "did I weigh 62.3 on tuesday?").await?;

    assert_eq!(WeighIn::query().count().await?, weigh_ins);
    assert_eq!(Activity::query().count().await?, 0);
    assert!(answer.cards.0.is_empty());

    Ok(())
}

#[laravel::test]
async fn unknown_tools_and_bad_arguments_go_back_as_errors(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("question", 0.95).replies(Generated {
            tool_calls: vec![
                ToolCall {
                    id: "call_1".into(),
                    name: "best_squat".into(),
                    arguments: json!({}),
                },
                ToolCall {
                    id: "call_2".into(),
                    name: "weigh_in_near".into(),
                    arguments: json!({ "day": "last tuesday" }),
                },
            ],
            ..Generated::default()
        }),
    );
    let member = member_with_history().await?;

    let answer = ask(&app, &member, "what's my best squat?").await?;

    let results = tool_results(&ai);
    assert_eq!(results[0]["error"], "There is no tool called `best_squat`.");
    assert!(
        results[1]["error"]
            .as_str()
            .unwrap()
            .starts_with("Bad arguments for `weigh_in_near`")
    );
    assert_eq!(
        answer.text,
        "I couldn't work that out from your logs. Try asking another way."
    );

    Ok(())
}

#[laravel::test]
async fn the_model_must_answer_after_four_rounds_of_look_ups(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let mut ai = FakeAi::new().decides("question", 0.95);
    for _ in 0..5 {
        ai = ai.replies(calling("weigh_ins", json!({})));
    }
    let ai = fake_ai(&app, ai);
    let member = member_with_history().await?;

    ask(&app, &member, "how am I trending?").await?;

    let generations = ai.generations();
    assert_eq!(generations.len(), 5);
    assert!(generations[..4].iter().all(|generation| !generation.tools.is_empty()));
    assert!(generations[4].tools.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_weigh_in_before_4_am_counts_for_the_day_before(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-12-01", "to": "2026-12-01" }),
            "58.3 kg on Tuesday.",
        ),
    );
    let member = member_with_history().await?;
    // 03:00 on Tuesday in Ho Chi Minh City still belongs to Monday...
    weighed(&member, 59.9, "2026-11-30T20:00:00Z").await?;

    ask(&app, &member, "what did I weigh on tuesday?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 1);
    assert_eq!(result["first"]["kg"], 58.3);

    Ok(())
}

/// Ho Chi Minh City time on a December or late-November date.
fn local(month: i8, day: i8, hour: i8) -> Timestamp {
    civil::date(2026, month, day)
        .at(hour, 0, 0, 0)
        .in_tz("Asia/Ho_Chi_Minh")
        .unwrap()
        .timestamp()
}

async fn ate(
    member: &User,
    month: i8,
    day: i8,
    hour: i8,
    slot: Slot,
    items: &[(&str, i64, f64)],
) -> laravel::Result<()> {
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot,
        eaten_at: local(month, day, hour),
        day: civil::date(2026, month, day),
    })
    .await?;
    for (name, calories, protein_g) in items {
        create!(FoodItem {
            meal_id: meal.id,
            name: *name,
            amount: "1 serving",
            calories: *calories,
            protein_g: *protein_g,
        })
        .await?;
    }

    Ok(())
}

async fn trained(member: &User, month: i8, day: i8, sets: &[(&Exercise, Option<f64>, i64)]) -> laravel::Result<()> {
    let workout = create!(Workout {
        user_id: member.id,
        message_id: None::<i64>,
        note: None::<String>,
        planned_day_id: None::<i64>,
        performed_at: local(month, day, 18),
    })
    .await?;
    for (position, (exercise, weight_kg, reps)) in sets.iter().enumerate() {
        create!(WorkoutSet {
            workout_id: workout.id,
            exercise_id: exercise.id,
            position: position as i64,
            weight_kg: *weight_kg,
            reps: *reps,
        })
        .await?;
    }

    Ok(())
}

#[laravel::test]
async fn the_prompt_no_longer_says_meals_and_workouts_are_coming(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(&app, answering("eating", json!({}), "Nothing logged yet."));
    let member = onboarded_member().await?;

    ask(&app, &member, "how am I eating?").await?;

    let first = &ai.generations()[0];
    assert!(!first.system.contains("coming soon"));
    let tools: Vec<&str> = first.tools.iter().map(|tool| tool.name.as_str()).collect();
    for tool in [
        "weigh_ins",
        "eating",
        "meals_on",
        "foods",
        "workouts",
        "exercise_history",
        "training_plan",
    ] {
        assert!(tools.contains(&tool), "{tool} is offered");
    }

    Ok(())
}

#[laravel::test]
async fn protein_on_a_day_adds_up_that_days_meals(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "meals_on",
            json!({ "day": "2026-12-02" }),
            "You had 87 g protein yesterday.",
        ),
    );
    let member = onboarded_member().await?;
    let stranger = onboarded_member().await?;
    ate(
        &member,
        12,
        2,
        8,
        Slot::Breakfast,
        &[("Eggs", 210, 18.0), ("Bánh mì", 300, 9.5)],
    )
    .await?;
    ate(&member, 12, 2, 19, Slot::Dinner, &[("Chicken rice", 650, 40.0)]).await?;
    // 02:00 on Thursday still belongs to Wednesday...
    ate(&member, 12, 3, 2, Slot::Snack, &[("Whey shake", 120, 20.0)]).await?;
    ate(&stranger, 12, 2, 12, Slot::Lunch, &[("Steak", 900, 70.0)]).await?;
    // ...because the late snack is stored on the Day it counts for.
    Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .filter(Meal::slot.eq(Slot::Snack))
        .update()
        .day(civil::date(2026, 12, 2))
        .await?;

    let answer = ask(&app, &member, "how much protein did I eat yesterday?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["kcal"], 1280);
    assert_eq!(result["protein_g"], 87.5);
    let meals = result["meals"].as_array().unwrap();
    assert_eq!(meals.len(), 3);
    assert_eq!(meals[0]["slot"], "breakfast");
    assert_eq!(meals[0]["time"], "08:00");
    assert_eq!(
        meals[0]["items"][1],
        json!({ "name": "Bánh mì", "amount": "1 serving", "kcal": 300, "protein_g": 9.5 })
    );
    assert_eq!(answer.text, "You had 87 g protein yesterday.");

    Ok(())
}

#[laravel::test]
async fn eating_over_a_week_counts_days_on_target_without_today(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "eating",
            json!({ "from": "2026-11-27", "to": "2026-12-03" }),
            "2 of 3 days on target.",
        ),
    );
    let member = onboarded_member().await?;
    ate(&member, 11, 28, 12, Slot::Lunch, &[("Big lunch", 3000, 120.0)]).await?;
    ate(&member, 11, 30, 12, Slot::Lunch, &[("Small lunch", 2000, 80.0)]).await?;
    ate(&member, 12, 1, 12, Slot::Lunch, &[("Big lunch", 2900, 130.0)]).await?;
    ate(&member, 12, 3, 7, Slot::Breakfast, &[("Oats", 400, 15.0)]).await?;
    ate(&member, 11, 20, 12, Slot::Lunch, &[("Too early", 5000, 200.0)]).await?;

    ask(&app, &member, "how many days did I hit my calories this week?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["logged_days"], 4);
    assert_eq!(result["target"], json!({ "kcal": 2800, "protein_g": 110 }));
    let finished = &result["finished_days"];
    assert_eq!(finished["count"], 3);
    assert_eq!(finished["days_on_target"], 2);
    assert_eq!(finished["average_kcal"], 2633);
    assert_eq!(finished["average_protein_g"], 110.0);
    assert_eq!(finished["highest"]["day"], "2026-11-28");
    assert_eq!(finished["lowest"]["kcal"], 2000);
    let today = result["days"].as_array().unwrap().last().unwrap();
    assert_eq!(
        today,
        &json!({ "day": "2026-12-03", "weekday": "Thursday", "kcal": 400, "protein_g": 15.0, "meals": 1, "so_far": true })
    );

    Ok(())
}

#[laravel::test]
async fn foods_are_found_by_part_of_their_name(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(&app, answering("foods", json!({ "name": "EGG" }), "Last on Tuesday."));
    let member = onboarded_member().await?;
    let stranger = onboarded_member().await?;
    ate(
        &member,
        11,
        29,
        8,
        Slot::Breakfast,
        &[("Boiled eggs", 140, 12.0), ("Toast", 160, 5.0)],
    )
    .await?;
    ate(&member, 12, 1, 8, Slot::Breakfast, &[("Egg fried rice", 520, 16.0)]).await?;
    ate(&stranger, 12, 2, 8, Slot::Breakfast, &[("Eggs", 140, 12.0)]).await?;

    ask(&app, &member, "when did I last have eggs?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 2);
    assert_eq!(result["protein_g"], 28.0);
    assert_eq!(result["items"][0]["name"], "Egg fried rice");
    assert_eq!(result["items"][0]["day"], "2026-12-01");
    assert_eq!(result["items"][1]["slot"], "breakfast");

    Ok(())
}

#[laravel::test]
async fn the_best_set_this_month_is_the_heaviest_one_logged(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "exercise_history",
            json!({ "name": "bench", "from": "2026-12-01", "to": "2026-12-03" }),
            "Your best bench this month is 82.5 kg × 3.",
        ),
    );
    let member = onboarded_member().await?;
    let bench = Exercise::create_named(member.id, "Bench press").await?;
    let squat = Exercise::create_named(member.id, "Squat").await?;
    trained(&member, 11, 20, &[(&bench, Some(80.0), 5), (&squat, Some(100.0), 5)]).await?;
    trained(&member, 12, 1, &[(&bench, Some(80.0), 6), (&bench, Some(82.5), 3)]).await?;
    trained(&member, 12, 2, &[(&bench, Some(80.0), 8)]).await?;
    let stranger = onboarded_member().await?;
    let theirs = Exercise::create_named(stranger.id, "Bench press").await?;
    trained(&stranger, 12, 2, &[(&theirs, Some(140.0), 1)]).await?;

    ask(&app, &member, "what's my best bench this month?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["exercise"], "Bench press");
    assert_eq!(result["sessions_in_range"], 2);
    assert_eq!(
        result["best_in_range"],
        json!({ "kg": 82.5, "reps": 3, "day": "2026-12-01" })
    );
    assert_eq!(result["best_ever"], result["best_in_range"]);
    assert_eq!(
        result["sessions"],
        json!([
            { "kg": 80.0, "reps": 8, "day": "2026-12-02", "sets": 1, "record": false },
            { "kg": 82.5, "reps": 3, "day": "2026-12-01", "sets": 2, "record": true },
        ])
    );

    Ok(())
}

#[laravel::test]
async fn an_unknown_exercise_lists_the_members_exercises(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering("exercise_history", json!({ "name": "deadlift" }), "No deadlifts yet."),
    );
    let member = onboarded_member().await?;
    Exercise::create_named(member.id, "Bench press").await?;
    Exercise::create_named(member.id, "Squat").await?;

    ask(&app, &member, "what's my best deadlift?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["found"], false);
    assert_eq!(result["exercises"], json!(["Bench press", "Squat"]));

    Ok(())
}

#[laravel::test]
async fn workouts_list_each_exercises_sets_newest_first(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "workouts",
            json!({ "from": "2026-11-26" }),
            "You trained twice this week.",
        ),
    );
    let member = onboarded_member().await?;
    let squat = Exercise::create_named(member.id, "Squat").await?;
    let pull_up = Exercise::create_named(member.id, "Pull-up").await?;
    trained(&member, 11, 20, &[(&squat, Some(90.0), 5)]).await?;
    trained(
        &member,
        11,
        30,
        &[(&squat, Some(100.0), 5), (&pull_up, None, 8), (&squat, Some(100.0), 4)],
    )
    .await?;
    trained(&member, 12, 2, &[(&pull_up, None, 10)]).await?;

    ask(&app, &member, "how often did I train this week?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 2);
    assert_eq!(result["training_days"], 2);
    assert_eq!(result["workouts"][0]["day"], "2026-12-02");
    assert_eq!(
        result["workouts"][1]["exercises"],
        json!([
            { "name": "Squat", "sets": [{ "kg": 100.0, "reps": 5 }, { "kg": 100.0, "reps": 4 }] },
            { "name": "Pull-up", "sets": [{ "kg": null, "bodyweight": true, "reps": 8 }] },
        ])
    );

    Ok(())
}

#[laravel::test]
async fn the_training_plan_is_the_confirmed_one(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(&app, answering("training_plan", json!({}), "Push on Monday."));
    let member = onboarded_member().await?;
    let draft = PlanDraft {
        name: "Push pull".into(),
        days: vec![DayDraft {
            weekday: 1,
            name: "Push".into(),
            exercises: vec![ExerciseTarget {
                name: "Bench press".into(),
                sets: 4,
                reps: 8,
                weight_kg: Some(60.0),
            }],
        }],
    };
    TrainingPlan::save_draft(member.id, &draft, PlanSource::Text, None)
        .await?
        .confirm()
        .await?;

    ask(&app, &member, "what's on my plan?").await?;

    assert_eq!(
        tool_results(&ai)[0],
        json!({
            "found": true,
            "name": "Push pull",
            "days": [{
                "weekday": "Mon",
                "name": "Push",
                "exercises": [{ "name": "Bench press", "sets": 4, "reps": 8, "kg": 60.0 }],
            }],
        })
    );

    Ok(())
}

#[laravel::test]
async fn advice_searches_the_web_on_open_router_and_lists_its_sources(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("question", 0.95).replies(Generated {
            text: "Aim for **1.6 g of protein per kg** a day.".into(),
            sources: vec![Source {
                url: "https://example.org/protein".into(),
                title: "Protein and muscle [meta-analysis]".into(),
            }],
            ..Generated::default()
        }),
    );
    let member = onboarded_member().await?;

    let answer = ask(&app, &member, "how much protein should I eat to build muscle?").await?;

    assert!(ai.generations()[0].web_search);
    assert_eq!(
        answer.text,
        "Aim for **1.6 g of protein per kg** a day.\n\n**Sources**\n\
         - [Protein and muscle meta-analysis](https://example.org/protein)"
    );

    Ok(())
}

#[laravel::test]
async fn deep_seek_members_research_through_their_open_router_key(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.95)
            .replies(calling("research", json!({ "query": "creatine for skinny lifters" })))
            .replies(Generated {
                text: "Creatine adds about 1 kg in a month.".into(),
                sources: vec![Source {
                    url: "https://example.org/creatine".into(),
                    title: "Creatine review".into(),
                }],
                ..Generated::default()
            })
            .replies(Generated {
                text: "Yes: **3–5 g a day** ([review](https://example.org/creatine)).".into(),
                ..Generated::default()
            }),
    );
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.expect("a connection");
    update!(connection {
        provider: Provider::DeepSeek,
        main_model: Some("deepseek-chat"),
        jev_key: Some("sk-or-v1-jev"),
        jev_key_last4: Some("-jev")
    })
    .await?;

    let answer = ask(&app, &member, "should I take creatine?").await?;

    let generations = ai.generations();
    assert!(!generations[0].web_search);
    assert!(generations[0].tools.iter().any(|tool| tool.name == "research"));
    assert!(generations[1].web_search);
    let models: Vec<String> = ai
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Generate { model, .. } => Some(model),
            _ => None,
        })
        .collect();
    assert_eq!(models, ["deepseek-chat", "deepseek/deepseek-v3.2", "deepseek-chat"]);
    assert_eq!(
        answer.text,
        "Yes: **3–5 g a day** ([review](https://example.org/creatine))."
    );

    Ok(())
}

#[laravel::test]
async fn deep_seek_without_an_open_router_key_answers_without_the_web(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("question", 0.95).replies(Generated {
            text: "Around 1.6 g per kg.".into(),
            ..Generated::default()
        }),
    );
    let member = onboarded_member().await?;
    let mut connection = AiConnection::of(member.id).await?.expect("a connection");
    update!(connection {
        provider: Provider::DeepSeek,
        main_model: Some("deepseek-chat")
    })
    .await?;

    ask(&app, &member, "how much protein?").await?;

    let generation = &ai.generations()[0];
    assert!(!generation.web_search);
    assert!(generation.tools.iter().all(|tool| tool.name != "research"));
    assert!(generation.system.contains("can't search the web"));

    Ok(())
}

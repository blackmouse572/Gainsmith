mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, ToolCall, Usage};
use app::check_ins::post_due;
use app::models::{
    AiUsage, Author, Card, FoodItem, Meal, Memory, MemorySource, Message, Purpose, Slot, SuggestionCard, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

use support::onboarded_member;

const ASK: &str = "what should I eat?";

/// Ho Chi Minh City is UTC+7. Tuesday 5 Jan 2027.
fn local(hour: i8, minute: i8) -> Timestamp {
    civil::date(2027, 1, 5)
        .at(hour, minute, 0, 0)
        .in_tz("Asia/Ho_Chi_Minh")
        .unwrap()
        .timestamp()
}

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

fn suggests(foods: serde_json::Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "suggest_foods".into(),
            arguments: json!({ "why": "No pork, from your Memories.", "foods": foods }),
        }],
        ..Generated::default()
    }
}

fn three_snacks() -> serde_json::Value {
    json!([
        { "name": "Greek yogurt + granola", "amount": "200 g + 40 g", "calories": 380, "protein_g": 22 },
        { "name": "Peanut butter banana toast", "amount": "2 slices", "calories": 420, "protein_g": 20 },
        { "name": "Chocolate milk + 2 boiled eggs", "amount": "400 ml + 2", "calories": 450, "protein_g": 28 }
    ])
}

/// 1,290 kcal and 60 g protein eaten by lunch, against the 2,800 kcal and 110 g Daily Target.
async fn ate_lunch(member: &User) -> laravel::Result<()> {
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: local(12, 30),
        day: civil::date(2027, 1, 5),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm gà xối mỡ",
        amount: "1 plate",
        calories: 1290,
        protein_g: 60.0,
    })
    .await?;

    Ok(())
}

async fn send(app: &Application, member: &User, text: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", text)])
        .await
        .assert_redirect_to("/");
}

async fn reply_to(text: &str) -> laravel::Result<Message> {
    let asked = Message::first_where(Message::text.eq(text))
        .await?
        .expect("member message");

    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("agent reply"))
}

fn suggestion(message: &Message) -> &SuggestionCard {
    message
        .cards
        .iter()
        .find_map(|card| match card {
            Card::Suggestion(card) => Some(card),
            _ => None,
        })
        .expect("a Suggestion Card")
}

#[laravel::test]
async fn asking_what_to_eat_returns_a_suggestion_sized_to_the_gap(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("suggestion", 0.92)
            .replies(suggests(three_snacks()))
            .spends(Usage::tokens(900, 120)),
    );
    let member = onboarded_member().await?;
    ate_lunch(&member).await?;
    app.travel_to(local(15, 4));

    send(&app, &member, ASK).await;

    let reply = reply_to(ASK).await?;
    assert_eq!(reply.text, "Three ideas that fit the 1,510 kcal you have left:");
    let card = suggestion(&reply);
    assert_eq!(card.slot, Slot::Snack);
    assert_eq!(card.time, "15:04");
    assert_eq!(card.title, "320 kcal behind pace");
    assert_eq!(card.why, "No pork, from your Memories.");
    assert_eq!(card.foods.len(), 3);
    assert_eq!(card.foods[2].name, "Chocolate milk + 2 boiled eggs");
    assert_eq!(card.foods[2].calories, 450);

    let prompt = &ai.generations()[0].system;
    assert!(prompt.contains("It is 15:04, time for a snack."), "{prompt}");
    assert!(
        prompt.contains("1,510 kcal and 50 g protein are still missing today"),
        "{prompt}"
    );

    let suggestion_usage = AiUsage::query()
        .filter(AiUsage::user_id.eq(member.id))
        .filter(AiUsage::model.eq("anthropic/claude-sonnet-4.5"))
        .first()
        .await?
        .expect("the Suggestion's usage");
    assert_eq!(suggestion_usage.purpose, Purpose::Message);
    assert_eq!(suggestion_usage.output_tokens, 120);

    Ok(())
}

#[laravel::test]
async fn foods_the_member_rules_out_are_never_suggested(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("suggestion", 0.92).replies(suggests(json!([
            { "name": "Phở bò", "amount": "1 bowl", "calories": 450, "protein_g": 25 },
            { "name": "Bánh mì trứng", "amount": "1 whole", "calories": 450, "protein_g": 17 }
        ]))),
    );
    let member = onboarded_member().await?;
    create!(Memory {
        user_id: member.id,
        text: "Avoids bò",
        source: MemorySource::Onboarding,
    })
    .await?;
    create!(Memory {
        user_id: member.id,
        text: "Doesn't eat pork",
        source: MemorySource::Thread,
    })
    .await?;
    app.travel_to(local(15, 0));

    send(&app, &member, ASK).await;

    let prompt = &ai.generations()[0].system;
    assert!(prompt.contains("- Avoids bò"), "{prompt}");
    assert!(prompt.contains("- Doesn't eat pork"), "{prompt}");
    let reply = reply_to(ASK).await?;
    let names: Vec<&str> = suggestion(&reply).foods.iter().map(|food| food.name.as_str()).collect();
    assert_eq!(names, ["Bánh mì trứng"]);
    assert_eq!(reply.text, "One idea that fits the 2,800 kcal you have left:");

    Ok(())
}

#[laravel::test]
async fn log_it_records_the_meal_and_updates_the_today_card(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("suggestion", 0.92)
            .replies(suggests(three_snacks())),
    );
    let member = onboarded_member().await?;
    ate_lunch(&member).await?;
    app.travel_to(local(15, 4));
    send(&app, &member, ASK).await;
    let reply = reply_to(ASK).await?;

    app.travel_to(local(15, 20));
    let log_it = || {
        app.post(format!("/messages/{}/suggested-meals", reply.id))
            .acting_as(&member)
            .from("/")
            .form([("food", "0")])
    };
    log_it().await.assert_redirect_to("/");
    log_it().await.assert_redirect_to("/");

    let meals = Meal::query()
        .filter(Meal::user_id.eq(member.id))
        .filter(Meal::message_id.eq(reply.id))
        .get()
        .await?;
    assert_eq!(meals.len(), 1, "a second tap logs nothing more");
    assert_eq!(meals[0].slot, Slot::Snack);
    let items = meals[0].items().await?;
    assert_eq!(items[0].name, "Greek yogurt + granola");
    assert_eq!(items[0].calories, 380);

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal.eaten", 1670)
        .equals("today.protein.eaten", 82)
        .equals("messages.1.cards.0.type", "suggestion")
        .equals("messages.1.cards.0.foods.0.logged", true)
        .equals("messages.1.cards.0.foods.1.logged", false);

    let activity_id = suggestion(&Message::find_or_fail(reply.id).await?).foods[0]
        .activity_id
        .expect("logged");
    app.post(format!("/activity/{activity_id}/undo"))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal.eaten", 1290)
        .equals("messages.1.cards.0.foods.0.logged", false);

    Ok(())
}

#[laravel::test]
async fn another_members_suggestion_cannot_be_logged(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("suggestion", 0.92)
            .replies(suggests(three_snacks())),
    );
    let member = onboarded_member().await?;
    let other = onboarded_member().await?;
    send(&app, &member, ASK).await;
    let reply = reply_to(ASK).await?;

    app.post(format!("/messages/{}/suggested-meals", reply.id))
        .acting_as(&other)
        .form([("food", "0")])
        .await
        .assert_not_found();
    app.post(format!("/messages/{}/suggested-meals", reply.id))
        .acting_as(&member)
        .form([("food", "5")])
        .await
        .assert_not_found();

    assert!(Meal::first_where(Meal::message_id.eq(reply.id)).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn no_suggestion_is_needed_once_the_daily_target_is_reached(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("suggestion", 0.92));
    let member = onboarded_member().await?;
    let meal = create!(Meal {
        user_id: member.id,
        message_id: None::<i64>,
        slot: Slot::Dinner,
        eaten_at: local(19, 0),
        day: civil::date(2027, 1, 5),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm tấm",
        amount: "3 plates",
        calories: 2900,
        protein_g: 115.0,
    })
    .await?;
    app.travel_to(local(20, 0));

    send(&app, &member, ASK).await;

    let reply = reply_to(ASK).await?;
    assert!(reply.text.starts_with("You've reached your Daily Target"));
    assert!(matches!(reply.cards[..], [Card::Today(_)]));
    assert!(ai.generations().is_empty());

    Ok(())
}

async fn afternoon_checks(member: &User) -> laravel::Result<Vec<Message>> {
    Message::query()
        .filter(Message::user_id.eq(member.id))
        .filter(Message::author.eq(Author::Agent))
        .filter(Message::reply_to_id.is_null())
        .get()
        .await
}

#[laravel::test]
async fn the_afternoon_check_nudges_only_a_member_behind_pace(app: Application) -> laravel::Result<()> {
    let behind = onboarded_member().await?;
    ate_lunch(&behind).await?;
    let on_pace = onboarded_member().await?;
    let meal = create!(Meal {
        user_id: on_pace.id,
        message_id: None::<i64>,
        slot: Slot::Lunch,
        eaten_at: local(12, 30),
        day: civil::date(2027, 1, 5),
    })
    .await?;
    create!(FoodItem {
        meal_id: meal.id,
        name: "Cơm tấm sườn bì chả",
        amount: "2 plates",
        calories: 1700,
        protein_g: 70.0,
    })
    .await?;

    app.travel_to(local(14, 0));
    post_due().await?;
    app.travel_to(local(15, 0));
    post_due().await?;

    let posted = afternoon_checks(&behind).await?;
    assert_eq!(posted.len(), 1);
    assert_eq!(
        posted[0].text,
        "Afternoon check. You're at 1,290 kcal, about 310 behind pace for 15:00."
    );
    assert!(
        matches!(&posted[0].cards[..], [Card::CheckIn(card)] if card.kicker == "Afternoon check · 15:00"),
        "the nudge offers a Suggestion but never posts one unasked"
    );
    assert!(afternoon_checks(&on_pace).await?.is_empty());

    Ok(())
}

fn suggests_with_reply(reply: &str, why: &str, foods: serde_json::Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "suggest_foods".into(),
            arguments: json!({ "reply": reply, "why": why, "foods": foods }),
        }],
        ..Generated::default()
    }
}

fn three_international_dinners() -> serde_json::Value {
    json!([
        { "name": "Chicken teriyaki don", "amount": "1 bowl", "calories": 720, "protein_g": 42 },
        { "name": "Spaghetti bolognese", "amount": "1 large plate", "calories": 780, "protein_g": 38 },
        { "name": "Chicken shawarma wrap", "amount": "1 wrap", "calories": 650, "protein_g": 40 }
    ])
}

#[laravel::test]
async fn the_members_own_words_shape_the_suggestion_and_its_reply(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("suggestion", 0.92).replies(suggests_with_reply(
            "Đổi gió đi bro, tối nay ăn Tây cho vui =))",
            "You asked for international food.",
            three_international_dinners(),
        )),
    );
    let member = onboarded_member().await?;
    ate_lunch(&member).await?;
    app.travel_to(local(18, 51));

    send(&app, &member, "gợi ý đồ quốc tế ăn tối").await;

    let reply = reply_to("gợi ý đồ quốc tế ăn tối").await?;
    assert_eq!(reply.text, "Đổi gió đi bro, tối nay ăn Tây cho vui =))");
    let card = suggestion(&reply);
    assert_eq!(card.why, "You asked for international food.");
    assert_eq!(card.foods[0].name, "Chicken teriyaki don");

    let generation = &ai.generations()[0];
    assert_eq!(generation.messages[0].text, "gợi ý đồ quốc tế ăn tối");
    assert!(
        generation.system.contains("The Member's message comes first."),
        "{}",
        generation.system
    );

    Ok(())
}

#[laravel::test]
async fn an_unclear_message_right_after_a_suggestion_asks_for_other_foods(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("suggestion", 0.92)
            .decides("nothing", 0.95)
            .replies(suggests(three_snacks()))
            .decides("small_talk", 0.4)
            .decides("small_talk", 0.4)
            .replies(suggests_with_reply(
                "Okela, đi một vòng thế giới nhé 🌍",
                "You asked for international food.",
                three_international_dinners(),
            )),
    );
    let member = onboarded_member().await?;
    ate_lunch(&member).await?;
    app.travel_to(local(18, 50));
    send(&app, &member, ASK).await;

    send(&app, &member, "Đồ quốc tế đi").await;

    let reply = reply_to("Đồ quốc tế đi").await?;
    assert!(!reply.cards.iter().any(|card| matches!(card, Card::Question(_))));
    assert_eq!(reply.text, "Okela, đi một vòng thế giới nhé 🌍");
    assert_eq!(suggestion(&reply).foods[1].name, "Spaghetti bolognese");

    let read = ai
        .decisions()
        .into_iter()
        .rfind(|decision| decision.question == "What is the Member's message about?")
        .expect("the message was read");
    assert!(
        read.context
            .starts_with("The coach just said: Three ideas that fit the 1,510 kcal you have left: (Suggested: Greek yogurt + granola;"),
        "{}",
        read.context
    );
    assert!(
        read.context.ends_with("The Member's message: Đồ quốc tế đi"),
        "{}",
        read.context
    );

    let follow_up = ai.generations().pop().expect("a second suggestion");
    let turns: Vec<&str> = follow_up.messages.iter().map(|turn| turn.text.as_str()).collect();
    assert_eq!(turns[0], ASK);
    assert!(turns[1].contains("(Suggested: Greek yogurt + granola;"), "{turns:?}");
    assert_eq!(turns[2], "Đồ quốc tế đi");
    assert!(
        follow_up.system.contains("Offer different foods this time"),
        "{}",
        follow_up.system
    );

    Ok(())
}

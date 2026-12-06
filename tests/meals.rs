mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall};
use app::models::{Activity, Card, FoodItem, Meal, Message, Slot, Subject, User};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use support::onboarded_member;

const LUNCH: &str = "lunch: cơm tấm sườn + trứng";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// The main model reading "cơm tấm sườn + trứng" as two Food Items.
fn reads_lunch() -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "log_meal".into(),
            arguments: json!({
                "slot": "lunch",
                "items": [
                    { "name": "Cơm tấm sườn", "amount": "1 plate", "calories": 670, "protein_g": 28 },
                    { "name": "Trứng ốp la", "amount": "1 egg", "calories": 90, "protein_g": 6.2 }
                ]
            }),
        }],
        ..Generated::default()
    }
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

async fn meal_of(member: &User) -> laravel::Result<Option<Meal>> {
    Meal::first_where(Meal::user_id.eq(member.id)).await
}

#[laravel::test]
async fn a_described_meal_is_saved_at_once_with_its_food_items(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let member = onboarded_member().await?;
    // 07:00 in Ho Chi Minh City, before anyone can be behind pace.
    app.travel_to("2026-12-02T00:00:00Z".parse::<Timestamp>()?);

    send(&app, &member, LUNCH).await;

    assert!(ai.calls().contains(&FakeCall::Generate {
        model: "anthropic/claude-sonnet-4.5".into(),
        images: 0,
    }));
    let meal = meal_of(&member).await?.expect("a Meal");
    assert_eq!(meal.slot, Slot::Lunch);
    let items = meal.items().await?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].name, "Cơm tấm sườn");
    assert_eq!(items[1].protein_g, 6.2);

    let activity = Activity::first_where(Activity::subject_type.eq(Subject::Meal))
        .await?
        .unwrap();
    assert_eq!(activity.subject_id, meal.id);
    assert_eq!(activity.summary, "Lunch: Cơm tấm sườn, Trứng ốp la");

    let reply = reply_to(LUNCH).await?;
    assert_eq!(
        reply.text,
        "Logged 760 kcal. 760 so far today, 2,040 kcal and 76 g protein to go."
    );
    assert!(matches!(reply.cards[0], Card::Meal(_)));
    assert!(matches!(reply.cards[1], Card::Today(_)));

    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal", json!({ "eaten": 760, "target": 2800 }))
        .equals("today.protein", json!({ "eaten": 34, "target": 110 }))
        .equals("messages.1.cards.0.type", "meal")
        .equals("messages.1.cards.0.slot", "lunch")
        .equals("messages.1.cards.0.items.0.calories", 670)
        .equals("messages.1.cards.1.type", "today")
        .equals("messages.1.cards.1.kcal.eaten", 760);

    Ok(())
}

#[laravel::test]
async fn editing_a_food_item_updates_the_meal_and_day_totals(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let member = onboarded_member().await?;
    send(&app, &member, LUNCH).await;
    let rice = meal_of(&member).await?.unwrap().items().await?.remove(0);

    app.put(format!("/food-items/{}", rice.id))
        .acting_as(&member)
        .from("/")
        .form([
            ("name", "Cơm tấm sườn"),
            ("amount", "half a plate"),
            ("calories", "335"),
            ("protein_g", "14"),
        ])
        .await
        .assert_redirect_to("/");

    let rice = FoodItem::find_or_fail(rice.id).await?;
    assert_eq!((rice.amount.as_str(), rice.calories), ("half a plate", 335));
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal.eaten", 425)
        .equals("messages.1.cards.0.items.0.amount", "half a plate")
        .equals("messages.1.cards.1.kcal.eaten", 425);

    Ok(())
}

#[laravel::test]
async fn food_item_edits_are_validated(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let member = onboarded_member().await?;
    send(&app, &member, LUNCH).await;
    let rice = meal_of(&member).await?.unwrap().items().await?.remove(0);

    app.put(format!("/food-items/{}", rice.id))
        .acting_as(&member)
        .from("/")
        .form([("name", ""), ("calories", "9000"), ("protein_g", "-1")])
        .await
        .assert_redirect_back_with_errors(&["name", "calories", "protein_g"]);

    Ok(())
}

#[laravel::test]
async fn the_today_card_totals_only_the_current_day(app: Application) -> laravel::Result<()> {
    fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.93)
            .decides("nothing", 0.9)
            .replies(reads_lunch())
            .decides("today", 0.9),
    );
    let member = onboarded_member().await?;

    // 02:30 on Thursday in Ho Chi Minh City still counts for Wednesday...
    app.travel_to("2026-12-02T19:30:00Z".parse::<Timestamp>()?);
    send(&app, &member, LUNCH).await;
    assert_eq!(meal_of(&member).await?.unwrap().day.to_string(), "2026-12-02");

    // ...and from 04:00 a new Day starts.
    app.travel_to("2026-12-02T21:30:00Z".parse::<Timestamp>()?);
    send(&app, &member, "how am I doing?").await;

    let reply = reply_to("how am I doing?").await?;
    assert_eq!(
        reply.text,
        "You've had 0 kcal and 0 g protein today. 2,800 kcal and 110 g protein to go."
    );
    let Card::Today(card) = &reply.cards[0] else {
        panic!("expected a Today Card, got {:?}", reply.cards);
    };
    assert_eq!(card.day.to_string(), "2026-12-03");
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal.eaten", 0)
        .equals("messages.1.cards.1.kcal.eaten", 760)
        .equals("messages.3.cards.0.kcal.eaten", 0);

    Ok(())
}

#[laravel::test]
async fn a_meal_logged_behind_pace_nudges_the_next_step(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let member = onboarded_member().await?;
    // 19:00 in Ho Chi Minh City: most of the 110 g protein should be in by now.
    app.travel_to("2026-12-02T12:00:00Z".parse::<Timestamp>()?);

    send(&app, &member, LUNCH).await;

    assert_eq!(
        reply_to(LUNCH).await?.text,
        "Logged 760 kcal. 760 so far today, 2,040 kcal and 76 g protein to go. You're about 60 g protein behind \
         pace, so make the next one protein-heavy. Ask me for ideas if you want."
    );

    Ok(())
}

#[laravel::test]
async fn undo_removes_the_meal_and_updates_the_totals(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let member = onboarded_member().await?;
    send(&app, &member, LUNCH).await;
    let Card::Meal(card) = reply_to(LUNCH).await?.cards[0].clone() else {
        panic!("expected a Meal Card");
    };

    app.post(format!("/activity/{}/undo", card.activity_id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    assert!(meal_of(&member).await?.is_none());
    assert_eq!(FoodItem::query().count().await?, 0);
    assert!(Activity::find_or_fail(card.activity_id).await?.is_undone());
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("today.kcal.eaten", 0)
        .equals("messages.1.cards.0.undone", true)
        .equals("messages.1.cards.0.items.0.name", "Cơm tấm sườn")
        .equals("messages.1.cards.1.kcal.eaten", 0);

    Ok(())
}

#[laravel::test]
async fn an_unclear_meal_gets_the_models_question(app: Application) -> laravel::Result<()> {
    let question = Generated {
        text: "One bánh mì, or two?".into(),
        ..Generated::default()
    };
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(question));
    let member = onboarded_member().await?;

    send(&app, &member, "bánh mì").await;

    assert!(meal_of(&member).await?.is_none());
    assert_eq!(reply_to("bánh mì").await?.text, "One bánh mì, or two?");

    Ok(())
}

#[laravel::test]
async fn another_members_food_items_are_not_found(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().decides("meal", 0.93).replies(reads_lunch()));
    let owner = onboarded_member().await?;
    let stranger = onboarded_member().await?;
    send(&app, &owner, LUNCH).await;
    let rice = meal_of(&owner).await?.unwrap().items().await?.remove(0);

    app.put(format!("/food-items/{}", rice.id))
        .acting_as(&stranger)
        .form([("name", "Nothing"), ("calories", "0"), ("protein_g", "0")])
        .await
        .assert_not_found();

    assert_eq!(FoodItem::find_or_fail(rice.id).await?.calories, 670);

    Ok(())
}

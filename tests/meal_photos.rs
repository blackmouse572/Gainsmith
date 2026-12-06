mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, Generated, ToolCall, Usage};
use app::models::{
    Activity, AiUsage, Card, FoodItem, Meal, Message, PlanSource, Purpose, Subject, TrainingPlan, User, WeighIn,
};
use app::photos;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use support::onboarded_member;

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

fn logs(arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: "log_meal".into(),
            arguments,
        }],
        ..Generated::default()
    }
}

/// The main model reading a plate of chicken rice it is sure about.
fn reads_chicken_rice() -> Generated {
    logs(json!({
        "slot": "dinner",
        "items": [
            { "name": "Cơm gà xối mỡ", "amount": "1 plate", "calories": 620, "protein_g": 34 },
            { "name": "Canh rau", "amount": "1 bowl", "calories": 80, "protein_g": 4 }
        ]
    }))
}

/// The main model guessing the portion of fried rice and asking once.
fn guesses_fried_rice() -> Generated {
    logs(json!({
        "slot": "dinner",
        "items": [
            { "name": "Chicken fried rice", "amount": "¾ plate (est.)", "calories": 590, "protein_g": 30, "low_confidence": true },
            { "name": "Cucumber", "amount": "4 slices", "calories": 20, "protein_g": 1 }
        ],
        "follow_up": { "question": "Was that a full plate or half?", "options": ["Full plate", "Half", "Two plates", "Five", "Too many"] }
    }))
}

/// The main model logging the fried rice again with the Member's answer.
fn relogs_half_a_plate() -> Generated {
    logs(json!({
        "slot": "dinner",
        "items": [
            { "name": "Chicken fried rice", "amount": "½ plate", "calories": 390, "protein_g": 20 },
            { "name": "Cucumber", "amount": "4 slices", "calories": 20, "protein_g": 1 }
        ]
    }))
}

async fn send_photo(app: &Application, member: &User, caption: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .attach("photo", Attachment::fake_image("plate.png", 320, 240))
        .form([("text", caption)])
        .await
        .assert_redirect_to("/");
}

async fn send(app: &Application, member: &User, text: &str) {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", text)])
        .await
        .assert_redirect_to("/");
}

async fn photo_message_of(member: &User) -> laravel::Result<Message> {
    Ok(Message::query()
        .filter(Message::user_id.eq(member.id))
        .filter(Message::photo_path.is_not_null())
        .first()
        .await?
        .expect("a photo message"))
}

async fn latest_reply(member: &User) -> laravel::Result<Message> {
    Ok(Message::query()
        .filter(Message::user_id.eq(member.id))
        .order_by(Message::id.desc())
        .first()
        .await?
        .expect("a reply"))
}

async fn meal_of(member: &User) -> laravel::Result<Meal> {
    Ok(Meal::first_where(Meal::user_id.eq(member.id)).await?.expect("a Meal"))
}

#[laravel::test]
async fn a_plate_photo_becomes_a_meal_with_its_photo_on_the_card(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.95)
            .replies(reads_chicken_rice())
            .spends(Usage::tokens(1_500, 200)),
    );
    let member = onboarded_member().await?;
    // 07:00 in Ho Chi Minh City, before anyone can be behind pace.
    app.travel_to("2026-12-02T00:00:00Z".parse::<Timestamp>()?);

    send_photo(&app, &member, "").await;

    assert!(ai.calls().contains(&FakeCall::Generate {
        model: "anthropic/claude-sonnet-4.5".into(),
        images: 1,
    }));
    let message = photo_message_of(&member).await?;
    let path = message.photo_path.clone().unwrap();
    assert!(path.starts_with(&format!("photos/{}/", member.id)));
    disk.assert_exists(&path).await;

    let meal = meal_of(&member).await?;
    assert_eq!(meal.photo_path.as_deref(), Some(path.as_str()));
    assert_eq!(meal.items().await?.len(), 2);
    let reply = latest_reply(&member).await?;
    assert_eq!(
        reply.text,
        "Logged 700 kcal. 700 so far today, 2,100 kcal and 72 g protein to go."
    );
    assert!(!reply.cards.iter().any(|card| matches!(card, Card::FollowUp(_))));

    let photo_usage = AiUsage::query()
        .filter(AiUsage::user_id.eq(member.id))
        .filter(AiUsage::purpose.eq(Purpose::MealPhoto))
        .get()
        .await?;
    assert_eq!(photo_usage.len(), 1);
    assert_eq!(photo_usage[0].input_tokens, 1_500);

    let photo_url = format!("/messages/{}/photo", message.id);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.0.photo_path", path.as_str())
        .equals("messages.1.cards.0.type", "meal")
        .equals("messages.1.cards.0.photo_url", photo_url.as_str())
        .equals("messages.1.cards.0.low_confidence", false);
    app.get(&photo_url).acting_as(&member).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn another_member_cannot_load_the_photo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    fake_ai(&app, FakeAi::new().decides("meal", 0.95).replies(reads_chicken_rice()));
    let member = onboarded_member().await?;
    let someone_else = onboarded_member().await?;
    send_photo(&app, &member, "dinner").await;
    let message = photo_message_of(&member).await?;

    app.get(format!("/messages/{}/photo", message.id))
        .acting_as(&someone_else)
        .await
        .assert_not_found();
    app.get(format!("/messages/{}/photo", message.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_low_confidence_meal_asks_once_and_the_answer_updates_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.95)
            .replies(guesses_fried_rice())
            .replies(relogs_half_a_plate()),
    );
    let member = onboarded_member().await?;

    send_photo(&app, &member, "").await;

    let meal = meal_of(&member).await?;
    assert_eq!(meal.follow_up.as_deref(), Some("Was that a full plate or half?"));
    assert!(meal.items().await?[0].low_confidence);
    let reply = latest_reply(&member).await?;
    let follow_ups: Vec<_> = reply
        .cards
        .iter()
        .filter_map(|card| match card {
            Card::FollowUp(card) => Some(card),
            _ => None,
        })
        .collect();
    assert_eq!(follow_ups.len(), 1);
    assert_eq!(follow_ups[0].options, ["Full plate", "Half", "Two plates", "Five"]);
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.low_confidence", true)
        .equals("messages.1.cards.0.items.0.low_confidence", true)
        .equals("messages.1.cards.2.type", "follow_up")
        .equals("messages.1.cards.2.closed", false);

    send(&app, &member, "Half").await;

    let items = meal_of(&member).await?.items().await?;
    assert_eq!(items[0].amount, "½ plate");
    assert_eq!(items[0].calories, 390);
    assert!(!items.iter().any(|item| item.low_confidence));
    let generation = ai.generations().pop().unwrap();
    assert_eq!(generation.messages.len(), 3);
    assert_eq!(generation.messages[0].images.len(), 1);
    assert_eq!(generation.messages[2].text, "Half");
    assert_eq!(FoodItem::query().count().await?, 2);
    let activity = Activity::first_where(Activity::subject_type.eq(Subject::Meal))
        .await?
        .unwrap();
    assert_eq!(activity.summary, "Dinner: Chicken fried rice, Cucumber");
    assert!(latest_reply(&member).await?.text.starts_with("Updated: 410 kcal."));
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.low_confidence", false)
        .equals("messages.1.cards.0.items.0.calories", 390)
        .equals("messages.1.cards.2.closed", true);

    // The question is closed, so the next message is read on its own.
    let generations = ai.generations().len();
    send(&app, &member, "Half").await;
    assert_eq!(ai.generations().len(), generations);
    assert_eq!(meal_of(&member).await?.items().await?[0].calories, 390);

    Ok(())
}

#[laravel::test]
async fn moving_on_keeps_the_best_guess_and_closes_the_question(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    fake_ai(&app, FakeAi::new().decides("meal", 0.95).replies(guesses_fried_rice()));
    let member = onboarded_member().await?;
    send_photo(&app, &member, "").await;

    send(&app, &member, "62.3").await;

    let meal = meal_of(&member).await?;
    assert!(meal.follow_up_closed_at.is_some());
    assert_eq!(meal.items().await?[0].calories, 590);
    assert!(meal.items().await?[0].low_confidence);
    assert_eq!(
        WeighIn::query().filter(WeighIn::user_id.eq(member.id)).count().await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn undoing_the_meal_deletes_its_photo(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    fake_ai(&app, FakeAi::new().decides("meal", 0.95).replies(reads_chicken_rice()));
    let member = onboarded_member().await?;
    send_photo(&app, &member, "").await;
    let message = photo_message_of(&member).await?;
    let path = message.photo_path.clone().unwrap();
    let activity = Activity::first_where(Activity::subject_type.eq(Subject::Meal))
        .await?
        .unwrap();

    app.post(format!("/activity/{}/undo", activity.id))
        .acting_as(&member)
        .from("/")
        .await
        .assert_redirect_to("/");

    disk.assert_missing(&path).await;
    assert_eq!(Meal::query().count().await?, 0);
    assert_eq!(Message::find_or_fail(message.id).await?.photo_path, None);
    app.get(format!("/messages/{}/photo", message.id))
        .acting_as(&member)
        .await
        .assert_not_found();
    app.get("/")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("messages.1.cards.0.undone", true)
        .equals("messages.1.cards.0.photo_url", Value::Null);

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_deletes_its_photos(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    fake_ai(&app, FakeAi::new().decides("meal", 0.95).replies(reads_chicken_rice()));
    let member = onboarded_member().await?;
    send_photo(&app, &member, "").await;
    let path = photo_message_of(&member).await?.photo_path.unwrap();

    app.delete("/settings/account")
        .acting_as(&member)
        .form([("password", "password")])
        .await
        .assert_redirect();

    disk.assert_missing(&path).await;

    Ok(())
}

#[laravel::test]
async fn a_photo_of_a_new_training_plan_is_read_in_the_thread(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("training_plan", 0.92).replies(Generated {
            tool_calls: vec![ToolCall {
                id: "call_1".into(),
                name: "save_training_plan".into(),
                arguments: json!({
                    "name": "Upper / Lower",
                    "days": [
                        { "weekday": 1, "name": "Upper", "exercises": [{ "name": "Bench press", "sets": 4, "reps": 8 }] },
                        { "weekday": 2, "name": "Lower", "exercises": [{ "name": "Squat", "sets": 4, "reps": 8 }] }
                    ]
                }),
            }],
            ..Generated::default()
        }),
    );
    let member = onboarded_member().await?;

    send_photo(&app, &member, "new plan from my PT").await;

    assert!(ai.calls().contains(&FakeCall::Generate {
        model: "anthropic/claude-sonnet-4.5".into(),
        images: 1,
    }));
    let draft = TrainingPlan::draft_of(member.id).await?.expect("a draft plan");
    assert_eq!(draft.source, PlanSource::Photo);
    let path = draft.photo_path.expect("the photo");
    disk.assert_exists(&path).await;
    assert!(matches!(latest_reply(&member).await?.cards[0], Card::Plan(_)));
    assert_eq!(Meal::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_message_needs_text_or_a_photo(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new());
    let member = onboarded_member().await?;

    app.post("/thread/messages")
        .acting_as(&member)
        .from("/")
        .form([("text", "  ")])
        .await
        .assert_invalid(&["text"]);

    app.post("/thread/messages")
        .acting_as(&member)
        .from("/")
        .attach("photo", Attachment::fake("notes.txt", 2))
        .await
        .assert_invalid(&["photo"]);

    Ok(())
}

#[laravel::test]
async fn a_typed_answer_is_checked_by_the_decision_model(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .decides("meal", 0.95)
            .replies(guesses_fried_rice())
            .decides("answer", 0.9)
            .replies(relogs_half_a_plate()),
    );
    let member = onboarded_member().await?;
    send_photo(&app, &member, "").await;

    send(&app, &member, "ate about half of it").await;

    assert!(ai.calls().iter().any(|call| matches!(
        call,
        FakeCall::Decide { question, .. } if question.starts_with("Does the Member's message answer")
    )));
    assert_eq!(meal_of(&member).await?.items().await?[0].calories, 390);

    Ok(())
}

#[laravel::test]
async fn context_shows_the_photos_the_member_sent(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    fake_ai(&app, FakeAi::new().decides("meal", 0.95).replies(reads_chicken_rice()));
    let member = onboarded_member().await?;
    send_photo(&app, &member, "dinner").await;
    let message = photo_message_of(&member).await?;

    app.get("/context")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals(
            "context.photos.0.url",
            format!("/messages/{}/photo", message.id).as_str(),
        )
        .equals("context.photos.0.caption", "dinner");

    Ok(())
}

fn encoded(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut bytes, format)
        .expect("an encoded photo");
    bytes.into_inner()
}

async fn size_sent(path: &str) -> laravel::Result<(String, (u32, u32))> {
    use base64::Engine;

    let sent = photos::image(path).await?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&sent.base64)
        .expect("base64");
    let photo = image::load_from_memory(&bytes).expect("a photo the models can read");

    Ok((sent.media_type, (photo.width(), photo.height())))
}

#[laravel::test]
async fn phone_photos_are_scaled_to_a_size_every_provider_reads(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    storage::put("photos/1/noodles.jpg", encoded(1600, 1200, image::ImageFormat::Jpeg)).await?;
    storage::put("photos/1/sheet.png", encoded(3024, 4032, image::ImageFormat::Png)).await?;

    assert_eq!(
        size_sent("photos/1/noodles.jpg").await?,
        ("image/jpeg".into(), (1568, 1176))
    );
    assert_eq!(
        size_sent("photos/1/sheet.png").await?,
        ("image/jpeg".into(), (1176, 1568))
    );
    let stored = image::load_from_memory(&storage::get("photos/1/noodles.jpg").await?).expect("the original");
    assert_eq!((stored.width(), stored.height()), (1600, 1200));
    disk.assert_exists("photos/1/sheet.png").await;

    Ok(())
}

#[laravel::test]
async fn tiny_photos_grow_to_the_smallest_size_jev_reads(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    storage::put("photos/1/thumb.png", encoded(320, 240, image::ImageFormat::Png)).await?;

    let (media_type, (width, height)) = size_sent("photos/1/thumb.png").await?;

    assert_eq!(media_type, "image/jpeg");
    assert!(width.min(height) >= 256 && width.max(height) <= 1568);
    assert!(width * height >= 78_400);

    Ok(())
}

#[test]
fn photos_that_already_fit_keep_their_size() {
    assert_eq!(photos::fitted_size(1200, 900), (1200, 900));
    assert_eq!(photos::fitted_size(1568, 1568), (1568, 1568));
    assert_eq!(photos::fitted_size(4000, 3000), (1568, 1176));
}

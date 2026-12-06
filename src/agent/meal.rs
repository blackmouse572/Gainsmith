use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, civil};
use serde::Deserialize;
use serde_json::json;

use super::{CONFIDENT, Failure, Reply};
use crate::ai::{self, AiClient, Decision, Generated, Generation, Image, Tool};
use crate::models::{
    Activity, AiConnection, AiUsage, Author, Card, FollowUpCard, FoodItem, FoodItemView, Meal, MealCard, Message,
    Purpose, Slot, Subject, TodayCard, User,
};
use crate::today::{Pace, Today, thousands};
use crate::{day, photos};

pub(super) const LOG_MEAL: &str = "log_meal";

/// The longest follow-up question kept, and how many quick answers it may offer.
const LONGEST_QUESTION: usize = 160;
const MOST_ANSWERS: usize = 4;

const NUTRITIONIST: &str = "You log meals for a gym tracker. The Member writes what they ate in Vietnamese, English \
or a mix. Call log_meal once with every food or drink as its own item, keeping the Member's own names (\"cơm tấm sườn\", \
\"trứng ốp la\"). Estimate a realistic amount for one serving when they don't say, and its calories and grams of \
protein for that amount, using typical Vietnamese portions for Vietnamese dishes. Only if you can't tell what they \
ate, reply with one short question instead of calling the tool.";

const PLATE_READER: &str = "You log meals for a gym tracker from a photo of the Member's plate, with an optional \
caption in Vietnamese, English or a mix (\"dinner, ate about 3/4\"). Call log_meal once with every food or drink you \
can see as its own item, named as the Member would say it (\"cơm gà xối mỡ\", \"canh rau\"), with the amount on the \
plate and its calories and grams of protein, using typical Vietnamese portions for Vietnamese dishes and taking the \
caption into account. Always log your best guess, even when unsure. Mark an item low_confidence when you can't judge \
its portion or what it is from the photo. When something you marked would change the total a lot, add follow_up: \
one short question in the Member's language that would settle it, with up to four short answers. Ask nothing when \
you are confident. If the photo shows no food or drink, reply in one sentence and call nothing.";

const RELOG: &str = "You asked the Member one question about this meal and they answered. Call log_meal again with \
the whole meal corrected by their answer. Mark low_confidence only what is still a guess, and add no follow_up.";

/// The main model reads the Meal into Food Items, from text or a plate photo; the Meal is saved at once, with a
/// Meal Card and a Today Card. When the photo leaves the model unsure, it saves its best guess and asks once.
pub async fn log(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    photo: Option<Image>,
) -> Result<Reply, Failure> {
    let from_photo = photo.is_some();
    let mut message = ai::Message::user(match subject.text.trim() {
        "" => "Here is my meal.",
        text => text,
    });
    if let Some(photo) = photo {
        message = message.image(photo);
    }
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;
    let generation = Generation {
        system: format!(
            "{} Today is {}. When the Member says they ate it on an earlier day, like \"yesterday\", set days_ago. \
             When they say what time they ate it, like \"at 7:30\" or \"lúc 7h\", set time.",
            if from_photo { PLATE_READER } else { NUTRITIONIST },
            today.strftime("%A %-d %B %Y")
        ),
        messages: vec![message],
        tools: vec![log_meal_tool()],
        ..Generation::default()
    };
    let generated = generate(ai, connection, subject, from_photo, &generation).await?;

    let Some(draft) = draft_of(&generated) else {
        let question = generated.text.trim();
        return Ok(Reply::new(match question {
            "" if from_photo => "I couldn't see a meal in that photo. Try another, or tell me what you ate.",
            "" => "What did you eat? Name the dishes and I'll log them.",
            question => question,
        }));
    };

    Ok(record(member, subject, draft).await?)
}

/// The main model's call, saved to the usage estimate as a message or a meal photo.
async fn generate(
    ai: &dyn AiClient,
    connection: &AiConnection,
    message: &Message,
    from_photo: bool,
    generation: &Generation,
) -> Result<Generated, Failure> {
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, generation).await?;
    AiUsage::record(
        message.user_id,
        Some(message.id),
        connection.provider,
        main_model,
        if from_photo {
            Purpose::MealPhoto
        } else {
            Purpose::Message
        },
        generated.usage,
    )
    .await?;

    Ok(generated)
}

fn draft_of(generated: &Generated) -> Option<Draft> {
    generated
        .tool_calls
        .iter()
        .find(|call| call.name == LOG_MEAL)
        .and_then(|call| serde_json::from_value::<Draft>(call.arguments.clone()).ok())
        .filter(|draft| !draft.items.is_empty())
}

/// What the main model hands to `log_meal`.
#[derive(Debug, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub slot: Option<String>,
    /// How many Days back the Member ate it: 0 for today, 1 for yesterday.
    #[serde(default)]
    pub days_ago: i64,
    /// The local time the Member ate it, "07:30", when they said.
    #[serde(default)]
    pub time: Option<String>,
    pub items: Vec<DraftItem>,
    #[serde(default)]
    pub follow_up: Option<FollowUpDraft>,
}

#[derive(Debug, Deserialize)]
pub struct DraftItem {
    pub name: String,
    #[serde(default)]
    pub amount: String,
    pub calories: f64,
    pub protein_g: f64,
    #[serde(default)]
    pub low_confidence: bool,
}

#[derive(Debug, Deserialize)]
pub struct FollowUpDraft {
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
}

impl Draft {
    fn is_low_confidence(&self) -> bool {
        self.items.iter().any(|item| item.low_confidence)
    }

    /// The question to ask, only when some item is a guess, trimmed to one short question with at most four answers.
    fn follow_up(&self) -> Option<(String, Vec<String>)> {
        let follow_up = self.follow_up.as_ref().filter(|_| self.is_low_confidence())?;
        let question = follow_up.question.trim();
        if question.is_empty() {
            return None;
        }
        let options = follow_up
            .options
            .iter()
            .map(|option| option.trim().chars().take(40).collect::<String>())
            .filter(|option| !option.is_empty())
            .take(MOST_ANSWERS)
            .collect();

        Some((question.chars().take(LONGEST_QUESTION).collect(), options))
    }
}

async fn save_items(meal_id: i64, draft_items: &[DraftItem]) -> laravel::Result<Vec<FoodItem>> {
    let mut items = Vec::with_capacity(draft_items.len());
    for item in draft_items {
        items.push(
            create!(FoodItem {
                meal_id,
                name: item.name.trim(),
                amount: item.amount.trim(),
                calories: item.calories.max(0.0).round() as i64,
                protein_g: (item.protein_g.max(0.0) * 10.0).round() / 10.0,
                low_confidence: item.low_confidence,
            })
            .await?,
        );
    }

    Ok(items)
}

pub(super) async fn record(member: &User, subject: &Message, draft: Draft) -> laravel::Result<Reply> {
    let when = day::When::days_back(draft.days_ago)
        .at_clock(draft.time.as_deref().and_then(day::clock_in))
        .picked(subject.logged_at);
    let now = laravel::now().timestamp();
    let Some(mut eaten_at) = when.moment(now, &member.time_zone)? else {
        return Ok(Reply::new(day::TOO_FAR_BACK));
    };
    let today_date = day::of(now, &member.time_zone)?;
    let local = eaten_at.in_tz(&member.time_zone)?;
    let named = draft.slot.as_deref().and_then(Slot::from_key);
    let slot = named.unwrap_or_else(|| Slot::at(local.hour(), local.minute()));
    let day = day::of(eaten_at, &member.time_zone)?;
    let backdated = day != today_date;
    if let (true, false, Some(slot)) = (backdated, when.has_time(), named) {
        eaten_at = usual_time(slot, day, &member.time_zone)?;
    }
    let follow_up = draft.follow_up().filter(|_| member.asks_when_unsure);

    let (meal, items, activity) = db::transaction(async |_tx| {
        let meal = create!(Meal {
            user_id: member.id,
            message_id: Some(subject.id),
            slot,
            eaten_at,
            day,
            photo_path: subject.photo_path.clone(),
            follow_up: follow_up.as_ref().map(|(question, _)| question.clone()),
        })
        .await?;
        let items = save_items(meal.id, &draft.items).await?;
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(subject.id),
            subject_type: Subject::Meal,
            subject_id: meal.id,
            summary: summary(slot, &items),
        })
        .await?;

        Ok((meal, items, activity))
    })
    .await?;

    let today = Today::on(member, day).await?;
    let calories: i64 = items.iter().map(|item| item.calories).sum();
    let text = if Meal::is_low_confidence(&items) {
        format!(
            "Logged my best guess, about {} kcal. Portions are hard to judge from a photo, so I've marked it low \
             confidence. Tap Edit on a line to fix it.",
            thousands(calories)
        )
    } else if !backdated {
        let logged = format!(
            "Logged {} kcal. {} so far today, {}",
            thousands(calories),
            thousands(today.kcal.eaten),
            lowercase_first(&today.summary())
        );
        match nudge(&today, now, &member.time_zone)? {
            Some(nudge) => format!("{logged} {nudge}"),
            None => logged,
        }
    } else {
        format!(
            "Logged {} kcal for {}. That Day comes to {} kcal and {} g protein.",
            thousands(calories),
            day::label(day, today_date),
            thousands(today.kcal.eaten),
            today.protein.eaten
        )
    };

    let mut reply = Reply::new(text)
        .card(meal_card(member, &meal, activity.id, &items)?)
        .card(today_card(&today));
    if let Some((question, options)) = follow_up {
        reply = reply.card(Card::FollowUp(FollowUpCard {
            meal_id: meal.id,
            question,
            options,
            closed: false,
        }));
    }

    Ok(reply)
}

/// Saves a Meal eaten now with its Food Items and Activity item, in the slot given or the one the clock suggests.
pub async fn save(
    member: &User,
    message_id: i64,
    slot: Option<Slot>,
    draft_items: &[DraftItem],
) -> laravel::Result<(Meal, Vec<FoodItem>, Activity)> {
    let eaten_at = laravel::now().timestamp();
    let local = eaten_at.in_tz(&member.time_zone)?;
    let slot = slot.unwrap_or_else(|| Slot::at(local.hour(), local.minute()));
    let day = day::of(eaten_at, &member.time_zone)?;

    db::transaction(async |_tx| {
        let meal = create!(Meal {
            user_id: member.id,
            message_id: Some(message_id),
            slot,
            eaten_at,
            day,
        })
        .await?;
        let items = save_items(meal.id, draft_items).await?;
        let activity = create!(Activity {
            user_id: member.id,
            message_id: Some(message_id),
            subject_type: Subject::Meal,
            subject_id: meal.id,
            summary: summary(slot, &items),
        })
        .await?;

        Ok((meal, items, activity))
    })
    .await
}

fn meal_card(member: &User, meal: &Meal, activity_id: i64, items: &[FoodItem]) -> laravel::Result<Card> {
    Ok(Card::Meal(MealCard {
        activity_id,
        meal_id: meal.id,
        slot: meal.slot,
        time: day::clock(meal.eaten_at, &member.time_zone)?,
        items: items.iter().map(FoodItemView::from).collect(),
        photo_url: meal.photo_url(),
        low_confidence: Meal::is_low_confidence(items),
        at: None,
        undone: false,
    }))
}

/// The low-confidence Meal whose question the agent asked just before this message, while it is still open.
pub(super) async fn open_follow_up(message: &Message) -> laravel::Result<Option<(Meal, FollowUpCard)>> {
    let previous = Message::query()
        .filter(Message::user_id.eq(message.user_id))
        .filter(Message::id.lt(message.id))
        .order_by(Message::id.desc())
        .first()
        .await?;
    let Some(follow_up) = previous
        .filter(|previous| previous.author == Author::Agent)
        .and_then(|previous| {
            previous.cards.iter().find_map(|card| match card {
                Card::FollowUp(card) => Some(card.clone()),
                _ => None,
            })
        })
    else {
        return Ok(None);
    };
    let meal = Meal::query()
        .filter(Meal::id.eq(follow_up.meal_id))
        .filter(Meal::user_id.eq(message.user_id))
        .filter(Meal::follow_up_closed_at.is_null())
        .first()
        .await?;

    Ok(meal.map(|meal| (meal, follow_up)))
}

/// Whether the Member's message answers the question, or moves on to something else. A tapped answer needs no model.
pub(super) async fn answers(
    ai: &dyn AiClient,
    connection: &AiConnection,
    message: &Message,
    follow_up: &FollowUpCard,
) -> Result<bool, Failure> {
    let text = message.text.trim();
    if follow_up
        .options
        .iter()
        .any(|option| option.trim().eq_ignore_ascii_case(text))
    {
        return Ok(true);
    }

    let decision = Decision::new("Does the Member's message answer the question the coach asked about their meal?")
        .context(&format!("Coach: {}\nMember: {text}", follow_up.question))
        .option("answer", "The message answers the question or corrects the meal.")
        .option(
            "something_else",
            "The message is about something else, such as another meal, a weigh-in or a workout.",
        );
    let decision_model = connection.decision_model.as_deref().unwrap_or_default();
    let decided = ai
        .decide(&connection.decision_credentials(), decision_model, &decision)
        .await?;
    if let Some(decided) = &decided {
        AiUsage::record(
            message.user_id,
            Some(message.id),
            connection.provider,
            decision_model,
            Purpose::Message,
            decided.usage,
        )
        .await?;
    }

    Ok(decided.is_some_and(|decided| decided.choice == "answer" && decided.confidence() >= CONFIDENT))
}

/// The Member's next message closes the question, whether it answered it or moved on, so it is asked only once.
pub(super) async fn close(mut meal: Meal) -> laravel::Result<Meal> {
    update!(meal {
        follow_up_closed_at: Some(laravel::now().timestamp())
    })
    .await?;

    Ok(meal)
}

/// The main model logs the Meal again with the Member's answer, replacing its Food Items.
pub(super) async fn answer(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    meal: Meal,
    message: &Message,
) -> Result<Reply, Failure> {
    let meal = close(meal).await?;
    let items = meal.items().await?;
    let photo = match &meal.photo_path {
        Some(path) => Some(photos::image(path).await?),
        None => None,
    };
    let from_photo = photo.is_some();
    let caption = match meal.message_id {
        Some(id) => Message::find(id).await?.map(|message| message.text).unwrap_or_default(),
        None => String::new(),
    };

    let mut first = ai::Message::user(match caption.trim() {
        "" => "Here is my meal.",
        caption => caption,
    });
    if let Some(photo) = photo {
        first = first.image(photo);
    }
    let logged: Vec<_> = items
        .iter()
        .map(|item| {
            json!({ "name": item.name, "amount": item.amount, "calories": item.calories, "protein_g": item.protein_g })
        })
        .collect();
    let generation = Generation {
        system: format!("{}\n\n{RELOG}", if from_photo { PLATE_READER } else { NUTRITIONIST }),
        messages: vec![
            first,
            ai::Message::assistant(&format!(
                "I logged {}. {}",
                serde_json::Value::Array(logged),
                meal.follow_up.as_deref().unwrap_or_default()
            )),
            ai::Message::user(&message.text),
        ],
        tools: vec![log_meal_tool()],
        ..Generation::default()
    };
    let generated = generate(ai, connection, message, from_photo, &generation).await?;

    let Some(draft) = draft_of(&generated) else {
        return Ok(Reply::new(
            "I'll keep my best guess. Tap Edit on a line of the Meal Card to fix it.",
        ));
    };
    let items = db::transaction(async |_tx| {
        FoodItem::query().filter(FoodItem::meal_id.eq(meal.id)).delete().await?;
        let items = save_items(meal.id, &draft.items).await?;
        Activity::query()
            .filter(Activity::subject_type.eq(Subject::Meal))
            .filter(Activity::subject_id.eq(meal.id))
            .update()
            .summary(summary(meal.slot, &items))
            .await?;

        Ok(items)
    })
    .await?;
    let activity = Activity::query()
        .filter(Activity::subject_type.eq(Subject::Meal))
        .filter(Activity::subject_id.eq(meal.id))
        .first()
        .await?;

    let today = Today::on(member, meal.day).await?;
    let calories: i64 = items.iter().map(|item| item.calories).sum();
    let mut reply = Reply::new(format!(
        "Updated: {} kcal. {} so far today, {}",
        thousands(calories),
        thousands(today.kcal.eaten),
        lowercase_first(&today.summary())
    ));
    if let Some(activity) = activity {
        reply = reply.card(meal_card(member, &meal, activity.id, &items)?);
    }

    Ok(reply.card(today_card(&today)))
}

/// When a backdated Meal of this slot was most likely eaten, on its Day.
fn usual_time(slot: Slot, day: civil::Date, time_zone: &str) -> laravel::Result<Timestamp> {
    let (hour, minute) = match slot {
        Slot::Breakfast => (8, 0),
        Slot::Lunch => (12, 30),
        Slot::Snack => (15, 30),
        Slot::Dinner => (19, 0),
    };

    Ok(day.at(hour, minute, 0, 0).in_tz(time_zone)?.timestamp())
}

/// The Today Card for where the Member stands now.
pub fn today_card(today: &Today) -> Card {
    Card::Today(TodayCard {
        day: today.day,
        kcal: Some(today.kcal),
        protein: Some(today.protein),
    })
}

fn summary(slot: Slot, items: &[FoodItem]) -> String {
    let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
    let slot = match slot {
        Slot::Breakfast => "Breakfast",
        Slot::Lunch => "Lunch",
        Slot::Dinner => "Dinner",
        Slot::Snack => "Snack",
    };

    format!("{slot}: {}", names.join(", "))
}

/// One next step when the Member has fallen behind pace for the time of day; nothing when they're on track.
fn nudge(today: &Today, now: Timestamp, time_zone: &str) -> laravel::Result<Option<String>> {
    let pace = today.pace_at(now, time_zone)?;
    if !pace.is_behind() {
        return Ok(None);
    }

    Ok(Some(if pace.protein_behind >= Pace::PROTEIN_SLACK {
        format!(
            "You're about {} g protein behind pace, so make the next one protein-heavy. Ask me for ideas if you want.",
            pace.protein_behind
        )
    } else {
        format!(
            "You're about {} kcal behind pace; a snack now keeps the evening easy. Ask me for ideas if you want.",
            thousands(pace.kcal_behind)
        )
    }))
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub(super) fn log_meal_tool() -> Tool {
    Tool {
        name: LOG_MEAL.into(),
        description: "Log what the Member ate as one Meal of Food Items.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "days_ago": {
                    "type": "integer",
                    "description": "0 when eaten today, 1 for yesterday, and so on."
                },
                "time": {
                    "type": "string",
                    "description": "The time of day the Member ate it, as HH:MM in 24 hours, only when they say it."
                },
                "slot": {
                    "type": "string",
                    "enum": ["breakfast", "lunch", "dinner", "snack"],
                    "description": "Only when the Member names the meal or it is obvious."
                },
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "The food as the Member called it." },
                            "amount": { "type": "string", "description": "Like \"1 plate\", \"2 eggs\", \"1 glass · 250 ml\"." },
                            "calories": { "type": "number", "description": "Kilocalories for that amount." },
                            "protein_g": { "type": "number", "description": "Grams of protein for that amount." },
                            "low_confidence": {
                                "type": "boolean",
                                "description": "True when this is a best guess you couldn't judge, such as a portion in a photo."
                            }
                        },
                        "required": ["name", "amount", "calories", "protein_g"]
                    }
                },
                "follow_up": {
                    "type": "object",
                    "description": "Only when a low_confidence item would change the total a lot: one short question that settles it.",
                    "properties": {
                        "question": { "type": "string" },
                        "options": {
                            "type": "array",
                            "items": { "type": "string" },
                            "maxItems": 4,
                            "description": "Up to four short answers, such as \"Half\", \"Whole\"."
                        }
                    },
                    "required": ["question"]
                }
            },
            "required": ["items"]
        }),
    }
}

//! The agent pipeline (ADR 0002): plain matching first, then the decision model, a cascade to the main model
//! when it is unsure, and one short question when both are.

pub mod live;
mod meal;
mod weigh_in;

use laravel::stream::StreamExt;

use crate::ai::{self, AiClient, AiError, Decided, Decision, Generation};
use crate::models::{AiConnection, Card, Intent, Message, QuestionCard, QuestionOption, User};
use crate::today::{Today, thousands};

/// The lowest probability the agent acts on without asking.
pub const CONFIDENT: f64 = 0.75;

const MOST_ANSWERS: usize = 3;

const COACH: &str = "You are Gainsmith, a friendly coach in a gym tracker that helps a skinny Member gain weight. \
Answer in one to three short sentences, in the language the Member wrote in. You can log weigh-ins and meals; \
logging workouts is coming soon, so never claim you logged one.";

/// What the agent says back: text plus typed Cards, independent of the Channel that draws them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub cards: Vec<Card>,
    pub failed: bool,
}

impl Reply {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }

    fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            failed: true,
            ..Self::default()
        }
    }
}

/// Runs the pipeline on one Member message. Provider errors become a failed reply; app errors are returned.
pub async fn respond(ai: &dyn AiClient, member: &User, message: &Message) -> laravel::Result<Reply> {
    match run(ai, member, message).await {
        Ok(reply) => Ok(reply),
        Err(Failure::Ai(error)) => Ok(Reply::failed(error.to_string())),
        Err(Failure::App(error)) => Err(error),
    }
}

async fn run(ai: &dyn AiClient, member: &User, message: &Message) -> Result<Reply, Failure> {
    let Some(connection) = AiConnection::of(member.id).await?.filter(AiConnection::is_ready) else {
        return Ok(Reply::failed(
            "Connect your AI in Settings so I can read your messages.",
        ));
    };
    let subject = subject_of(message).await?;

    let intent = match message.intent {
        Some(intent) => intent,
        None if weigh_in::is_bare(&subject.text) => Intent::WeighIn,
        None => match classify(ai, &connection, &subject.text).await? {
            Classified::Sure(intent) => intent,
            Classified::Unsure(likely) => return Ok(ask(&subject, likely)),
        },
    };

    act(ai, &connection, member, &subject, message.id, intent).await
}

/// The message to act on: the one a Question Card asked about, when this message answers it.
async fn subject_of(message: &Message) -> laravel::Result<Message> {
    let Some(about_id) = message.about_id else {
        return Ok(message.clone());
    };
    let about = Message::query()
        .filter(Message::id.eq(about_id))
        .filter(Message::user_id.eq(message.user_id))
        .first()
        .await?;

    Ok(about.unwrap_or_else(|| message.clone()))
}

enum Classified {
    Sure(Intent),
    Unsure(Vec<Intent>),
}

async fn classify(ai: &dyn AiClient, connection: &AiConnection, text: &str) -> Result<Classified, AiError> {
    let credentials = connection.credentials();
    let decision_model = connection.decision_model.as_deref().unwrap_or_default();
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let decision = intent_decision(text);

    let first = ai.decide(&credentials, decision_model, &decision).await?;
    if let Some(intent) = confident(first.as_ref()) {
        return Ok(Classified::Sure(intent));
    }
    if main_model == decision_model {
        return Ok(Classified::Unsure(likely(first.as_ref())));
    }

    let second = ai.decide(&credentials, main_model, &decision).await?;
    if let Some(intent) = confident(second.as_ref()) {
        return Ok(Classified::Sure(intent));
    }

    Ok(Classified::Unsure(likely(second.as_ref().or(first.as_ref()))))
}

fn intent_decision(text: &str) -> Decision {
    Intent::ALL.into_iter().fold(
        Decision::new("What is the Member's message about?").context(text),
        |decision, intent| decision.option(intent.key(), intent.description()),
    )
}

fn confident(decided: Option<&Decided>) -> Option<Intent> {
    let decided = decided?;
    if decided.confidence() < CONFIDENT {
        return None;
    }

    Intent::from_key(&decided.choice)
}

/// The likeliest readings, best first, to offer as answers.
fn likely(decided: Option<&Decided>) -> Vec<Intent> {
    let Some(decided) = decided else {
        return vec![Intent::WeighIn, Intent::Meal, Intent::Workout];
    };
    let mut ranked: Vec<(Intent, f64)> = decided
        .probabilities
        .iter()
        .filter_map(|(key, probability)| Some((Intent::from_key(key)?, *probability)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    ranked
        .into_iter()
        .take(MOST_ANSWERS)
        .map(|(intent, _)| intent)
        .collect()
}

fn ask(subject: &Message, likely: Vec<Intent>) -> Reply {
    Reply::new("").card(Card::Question(QuestionCard {
        question: "What should I log this as?".into(),
        hint: "Or just type it in your own words.".into(),
        options: likely
            .into_iter()
            .map(|intent| QuestionOption {
                label: intent.label().into(),
                intent,
            })
            .collect(),
        about_id: subject.id,
    }))
}

async fn act(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    replying_to: i64,
    intent: Intent,
) -> Result<Reply, Failure> {
    match intent {
        Intent::WeighIn => match weigh_in::find(&subject.text) {
            Some(weight_kg) => Ok(weigh_in::record(member, subject.id, weight_kg).await?),
            None => Ok(Reply::new(
                "What did you weigh, in kg? Just send the number, like 62.3.",
            )),
        },
        Intent::Meal => meal::log(ai, connection, member, subject.id, &subject.text).await,
        Intent::Workout => Ok(Reply::new(
            "I can log weigh-ins and meals so far. Logging workouts is coming soon.",
        )),
        Intent::Today => {
            let today = Today::of(member).await?;
            Ok(Reply::new(format!(
                "You've had {} kcal and {} g protein today. {}",
                thousands(today.kcal.eaten),
                today.protein.eaten,
                today.summary()
            ))
            .card(meal::today_card(&today)))
        }
        Intent::Correction => Ok(Reply::new(
            "Tap Undo on the Card you want to take back. Editing a log here is coming soon.",
        )),
        Intent::Question | Intent::SmallTalk => chat(ai, connection, member.id, replying_to, &subject.text).await,
    }
}

/// The main model writes the reply, streamed to the Member as it arrives.
async fn chat(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member_id: i64,
    replying_to: i64,
    text: &str,
) -> Result<Reply, Failure> {
    let generation = Generation {
        system: COACH.into(),
        messages: vec![ai::Message::user(text)],
        tools: Vec::new(),
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let mut stream = ai.stream(&connection.credentials(), main_model, &generation).await?;

    let mut reply = String::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        reply.push_str(&chunk);
        live::delta(member_id, replying_to, &chunk).await?;
    }

    Ok(Reply::new(reply.trim()))
}

pub(crate) enum Failure {
    Ai(AiError),
    App(laravel::Error),
}

impl From<AiError> for Failure {
    fn from(error: AiError) -> Self {
        Failure::Ai(error)
    }
}

impl From<laravel::Error> for Failure {
    fn from(error: laravel::Error) -> Self {
        Failure::App(error)
    }
}

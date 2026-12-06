//! The agent pipeline (ADR 0002): plain matching first, then the decision model, a cascade to the main model
//! when it is unsure, and one short question when both are.

mod answer;
mod check_in;
mod conversation;
mod correction;
mod daily_target;
mod data;
pub mod live;
pub mod meal;
mod memory;
mod suggestion;
pub mod training_plan;
mod weigh_in;
mod workout;

pub use memory::states_a_fact;

use std::sync::Arc;

use laravel::stream::StreamExt;

use crate::ai::{self, AiClient, AiError, Chunk, Credentials, Decided, Decision, Generation, Image, Usage};
use crate::models::{
    AiConnection, AiUsage, Author, Card, FixAiKeyCard, Intent, Memory, Message, PlannedDay, Purpose, QuestionCard,
    QuestionOption, TrainingPlan, User, WeighIn,
};
use crate::photos;
use crate::today::{Today, thousands};

/// The lowest probability the agent acts on without asking.
pub const CONFIDENT: f64 = 0.75;

const MOST_ANSWERS: usize = 3;

/// How Gainsmith sounds wherever the main model writes to the Member.
const PERSONALITY: &str = "Sound like an upbeat gym buddy with a bit of personality: warm, playful, quick with \
a light joke or a hype line, and mirror the Member's tone and slang (\"bro\", \"=))\"). At most one emoji. Never \
preachy, never robotic.";

const COACH: &str = "You are Gainsmith, a friendly coach in a gym tracker that helps a skinny Member gain weight. \
Answer in one to three short sentences. You can log weigh-ins, meals and workouts, and set reminders.";

/// What makes small talk feel like a training partner rather than a chatbot.
const PARTNER: &str = "Be a partner, not a responder. Answer what the Member said first; a greeting gets a greeting, \
not their numbers. When it fits, notice one useful thing from where they stand and offer one next step, like asking \
whether they want food ideas for the protein gap or mentioning today's session. Don't list foods yourself: when they \
want ideas, they get them with a Log it button on each. Skip all this when they're joking around or venting, and \
never lecture.";

/// Small talk without tools: logging happens elsewhere in the pipeline.
const TALKS_ONLY: &str = "This reply logs nothing, so never say something is logged. The app does log from the \
Thread, so never say it can't: when the Member wants something logged, ask them to send just that, like \"ate 2 bánh \
mì trứng\". Numbers about the Member come only from where they stand below. When they mention eating something \
that isn't logged, ask what it was instead of guessing amounts.";

const MEMORIES: &str = "What the Member has told you (their Memories). Respect these in every answer, \
and never suggest something they rule out:";

const PHOTOS_OFF: &str = "Reading meal photos is off in Settings, Preferences. Tell me what you ate in a few words \
and I'll log it.";

const PLAN_EDITS_OFF: &str = "Changing your Training Plan from the Thread is off in Settings, Preferences. Turn on \
\"Update the Training Plan from chat\", or edit the plan on Context.";

/// What the agent says back: text plus typed Cards, independent of the Channel that draws them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub cards: Vec<Card>,
    pub failed: bool,
    /// The provider refused the Member's key, so the message waits to be retried once it is fixed.
    pub awaiting_key: bool,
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

    /// The emoji the agent reacts to the Member's message with, for what the reply logged. Talk gets none.
    pub fn reaction(&self) -> Option<&'static str> {
        if self.failed {
            return None;
        }
        if self.cards.iter().any(|card| matches!(card, Card::Workout(_))) {
            Some("💪")
        } else if self
            .cards
            .iter()
            .any(|card| matches!(card, Card::Meal(_) | Card::WeighIn(_)))
        {
            Some("👍")
        } else if self.cards.iter().any(|card| matches!(card, Card::Remembered(_))) {
            Some("❤️")
        } else {
            None
        }
    }

    fn failed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            failed: true,
            ..Self::default()
        }
    }

    fn awaiting_key(error: &AiError, message: &Message) -> Self {
        let title = match error {
            AiError::OutOfCredit { provider } => format!("{} says your credit has run out", provider.name()),
            AiError::Rejected { provider, .. } => format!("{} rejected your key", provider.name()),
            _ => "Your AI key stopped working".to_owned(),
        };

        Self {
            failed: true,
            awaiting_key: true,
            ..Self::default()
        }
        .card(Card::FixAiKey(FixAiKeyCard {
            title,
            text: "Your message is saved. I'll answer it as soon as the key works again.".into(),
            message_id: message.id,
            fixed: false,
        }))
    }
}

/// Runs the pipeline on one Member message. Provider errors become a failed reply; app errors are returned.
pub async fn respond(ai: &Arc<dyn AiClient>, member: &User, message: &Message) -> laravel::Result<Reply> {
    match run(ai, member, message).await {
        Ok(reply) => Ok(reply),
        Err(Failure::Ai(error)) if error.needs_new_key() => Ok(Reply::awaiting_key(&error, message)),
        Err(Failure::Ai(error)) => Ok(Reply::failed(error.to_string())),
        Err(Failure::App(error)) => Err(error),
    }
}

async fn run(shared: &Arc<dyn AiClient>, member: &User, message: &Message) -> Result<Reply, Failure> {
    let ai = &**shared;
    let Some(connection) = AiConnection::of(member.id).await?.filter(AiConnection::is_ready) else {
        return Ok(Reply::failed(
            "Connect your AI in Settings so I can read your messages.",
        ));
    };
    let subject = subject_of(message).await?;
    let plain = match message.intent {
        Some(_) => None,
        None if subject.photo_path.is_some() => None,
        None => read_plainly(member.id, &subject.text).await?,
    };

    // The message right after a question about a low-confidence Meal closes it: it either answers it or moves on.
    if let Some((meal, follow_up)) = meal::open_follow_up(message).await? {
        let answering = message.intent.is_none()
            && plain.is_none()
            && message.photo_path.is_none()
            && meal::answers(ai, &connection, message, &follow_up).await?;
        if answering {
            return meal::answer(ai, &connection, member, meal, message).await;
        }
        meal::close(meal).await?;
    }

    let photo = match &subject.photo_path {
        Some(path) => Some(photos::image(path).await?),
        None => None,
    };
    let intent = match (message.intent, plain) {
        (Some(intent), _) | (None, Some(intent)) => intent,
        (None, None) => {
            let offered = suggestion::just_offered(&subject).await?;
            let earlier = last_said(&subject).await?;
            let reading = classify(
                ai,
                &Readers::of(&connection),
                &subject.text,
                photo.as_ref(),
                earlier.as_deref(),
            )
            .await?;
            spent(&connection, message, &reading.spent).await?;
            match reading.value {
                Classified::Sure(intent) => intent,
                // Right after a Suggestion, an unclear message like "đồ quốc tế đi" is asking for other foods.
                Classified::Unsure(_) if offered.is_some() && subject.photo_path.is_none() => Intent::Suggestion,
                Classified::Unsure(likely)
                    if member.asks_when_unsure && worth_asking(member, &likely, photo.is_some()) =>
                {
                    return Ok(ask(&subject, likely));
                }
                Classified::Unsure(likely) => likely.first().copied().unwrap_or(Intent::SmallTalk),
            }
        }
    };
    let remembered = if !member.remembers || plain.is_some() || subject.text.trim().is_empty() {
        Vec::new()
    } else {
        memory::remember(ai, &connection, member, message, &subject).await?
    };

    let reply = act(shared, &connection, member, &subject, message.id, intent, photo).await?;

    Ok(remembered.into_iter().map(Card::Remembered).fold(reply, Reply::card))
}

/// How far back the Thread still frames a new message.
const RECENT_SECONDS: i64 = 3 * 60 * 60;

/// How many earlier messages the models read with a new one.
const RECENT_MESSAGES: u64 = 24;

/// The Thread's last few turns before this message, oldest first, so a follow-up like "đồ quốc tế đi" reads in
/// context. Starts at a Member turn, as some providers require.
async fn history(message: &Message) -> laravel::Result<Vec<ai::Message>> {
    let mut earlier = Message::query()
        .filter(Message::user_id.eq(message.user_id))
        .filter(Message::id.lt(message.id))
        .order_by(Message::id.desc())
        .limit(RECENT_MESSAGES)
        .get()
        .await?;
    earlier.reverse();

    let turns: Vec<ai::Message> = earlier
        .iter()
        .filter(|earlier| message.created_at.as_second() - earlier.created_at.as_second() <= RECENT_SECONDS)
        .filter_map(|earlier| {
            let said = said(earlier);
            match earlier.author {
                _ if said.is_empty() => None,
                Author::Member => Some(ai::Message::user(&said)),
                Author::Agent => Some(ai::Message::assistant(&said)),
            }
        })
        .skip_while(|turn| turn.role != ai::Role::User)
        .collect();

    Ok(turns)
}

/// What the coach's last reply said, for reading the Member's next message.
async fn last_said(message: &Message) -> laravel::Result<Option<String>> {
    let turns = history(message).await?;

    Ok(turns
        .last()
        .filter(|turn| turn.role == ai::Role::Assistant)
        .map(|turn| format!("The coach just said: {}", turn.text)))
}

/// A message in words a model reads: its text, plus the foods a Suggestion Card offered.
fn said(message: &Message) -> String {
    let offered = message.cards.iter().find_map(|card| match card {
        Card::Suggestion(card) => Some(suggestion::offered(card)),
        _ => None,
    });

    [message.text.trim().to_owned(), offered.unwrap_or_default()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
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

/// Reads plain notation, like "62.3", "bench 80x8x3" or "what's today?", which needs no model and never
/// states a lasting fact.
pub async fn read_plainly(member_id: i64, text: &str) -> laravel::Result<Option<Intent>> {
    Ok(if weigh_in::is_bare(text) {
        Some(Intent::WeighIn)
    } else if training_plan::asks_for_today(text) {
        Some(Intent::PlannedDay)
    } else if workout::is_known(member_id, text).await? {
        Some(Intent::Workout)
    } else {
        None
    })
}

/// The keys and models that read a message: the decision model first, then the main model when it is unsure.
#[derive(Clone, Debug)]
pub struct Readers {
    pub decision: Credentials,
    pub decision_model: String,
    pub main: Credentials,
    pub main_model: String,
}

impl Readers {
    pub fn of(connection: &AiConnection) -> Self {
        Self {
            decision: connection.decision_credentials(),
            decision_model: connection.decision_model.clone().unwrap_or_default(),
            main: connection.credentials(),
            main_model: connection.main_model.clone().unwrap_or_default(),
        }
    }

    /// Without Jev the main model is also the decision model and reports its own confidence (ADR 0002),
    /// so there is nothing to cascade to.
    fn can_cascade(&self) -> bool {
        self.main_model != self.decision_model
    }
}

/// What reading a message concluded, whether it cascaded to the main model, and what each call spent.
#[derive(Clone, Debug)]
pub struct Reading<T> {
    pub value: T,
    pub cascaded: bool,
    pub spent: Vec<Spent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spent {
    pub model: String,
    pub usage: Usage,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Classified {
    Sure(Intent),
    /// Neither model was confident: the likeliest intents, best first, to offer on a Question Card.
    Unsure(Vec<Intent>),
}

/// Which intent a message, and the photo sent with it, has: by the decision model and then the main model.
/// `earlier` is what the coach just said, when the message may be answering it.
pub async fn classify(
    ai: &dyn AiClient,
    readers: &Readers,
    text: &str,
    photo: Option<&Image>,
    earlier: Option<&str>,
) -> Result<Reading<Classified>, AiError> {
    let reading = cascade(ai, readers, &intent_decision(text, photo, earlier)).await?;
    let value = match confident(reading.value.as_ref()) {
        Some(intent) => Classified::Sure(intent),
        None => Classified::Unsure(likely(reading.value.as_ref())),
    };

    Ok(Reading {
        value,
        cascaded: reading.cascaded,
        spent: reading.spent,
    })
}

/// Asks the decision model, and the main model when the first answer is below [`CONFIDENT`]. The value is
/// the last answer given.
async fn cascade(
    ai: &dyn AiClient,
    readers: &Readers,
    decision: &Decision,
) -> Result<Reading<Option<Decided>>, AiError> {
    let first = ai.decide(&readers.decision, &readers.decision_model, decision).await?;
    let mut reading = Reading {
        spent: spending(&readers.decision_model, first.as_ref()),
        value: first,
        cascaded: false,
    };
    let sure = reading
        .value
        .as_ref()
        .is_some_and(|decided| decided.confidence() >= CONFIDENT);
    if sure || !readers.can_cascade() {
        return Ok(reading);
    }

    let second = ai.decide(&readers.main, &readers.main_model, decision).await?;
    reading.spent.extend(spending(&readers.main_model, second.as_ref()));
    reading.cascaded = true;
    reading.value = second.or(reading.value);

    Ok(reading)
}

fn spending(model: &str, decided: Option<&Decided>) -> Vec<Spent> {
    decided
        .map(|decided| Spent {
            model: model.to_owned(),
            usage: decided.usage,
        })
        .into_iter()
        .collect()
}

fn intent_decision(text: &str, photo: Option<&Image>, earlier: Option<&str>) -> Decision {
    let text = match (photo, text.trim()) {
        (Some(_), "") => "(A photo with no caption.)",
        _ => text,
    };
    let context = match earlier {
        Some(earlier) => format!("{earlier}\n\nThe Member's message: {text}"),
        None => text.to_owned(),
    };
    let decision = match photo {
        Some(photo) => Decision::new("What is the Member's message and photo about?")
            .context(&context)
            .image(photo.clone()),
        None => Decision::new("What is the Member's message about?").context(&context),
    };

    Intent::ALL.into_iter().fold(decision, |decision, intent| {
        decision.option(intent.key(), intent.description())
    })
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

/// Whether an unsure reading gets a Question Card rather than an answer. A misread is only costly when it would
/// log or change something: talk just gets answered. Without `converses` the reply to talk can't log, so any
/// likely reading that writes is worth asking about; the conversation agent can log, so only the likeliest counts.
fn worth_asking(member: &User, likely: &[Intent], photo: bool) -> bool {
    if photo {
        return true;
    }
    match likely.first() {
        None => true,
        Some(first) if member.converses => first.writes(),
        Some(_) => likely.iter().any(|intent| intent.writes()),
    }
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
    shared: &Arc<dyn AiClient>,
    connection: &AiConnection,
    member: &User,
    subject: &Message,
    replying_to: i64,
    intent: Intent,
    photo: Option<Image>,
) -> Result<Reply, Failure> {
    let ai = &**shared;
    match intent {
        Intent::SmallTalk | Intent::Question if member.converses => {
            conversation::reply(Arc::clone(shared), connection, member, subject, replying_to).await
        }
        Intent::WeighIn => match weigh_in::find(&subject.text, member.units) {
            Some(weight_kg) => {
                let when = crate::day::When::days_back(crate::day::days_back(&subject.text).unwrap_or_default())
                    .at_clock(crate::day::clock_in(&subject.text))
                    .picked(subject.logged_at);
                Ok(weigh_in::record(member, subject.id, weight_kg, when).await?)
            }
            None => Ok(Reply::new(format!(
                "What did you weigh? Just send the number, like {}.",
                weigh_in::example(member.units)
            ))),
        },
        Intent::Meal if photo.is_some() && !member.reads_photos && subject.text.trim().is_empty() => {
            Ok(Reply::new(PHOTOS_OFF))
        }
        Intent::Meal => meal::log(ai, connection, member, subject, photo.filter(|_| member.reads_photos)).await,
        Intent::Workout => workout::log(ai, connection, member, subject).await,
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
        Intent::Correction => correction::correct(ai, connection, member, subject).await,
        Intent::CheckIn => check_in::schedule(ai, connection, member, subject).await,
        Intent::TrainingPlan if !member.edits_plan_from_chat && TrainingPlan::current(member.id).await?.is_some() => {
            Ok(Reply::new(PLAN_EDITS_OFF))
        }
        Intent::TrainingPlan => training_plan::propose(ai, connection, member, subject, photo).await,
        Intent::PlannedDay => Ok(training_plan::today(member).await?),
        Intent::Question => answer::question(ai, connection, member, subject, replying_to).await,
        Intent::Suggestion => suggestion::suggest(ai, connection, member, subject, replying_to).await,
        Intent::DailyTarget => daily_target::change(ai, connection, member, subject).await,
        Intent::SmallTalk => chat(ai, connection, member, replying_to, subject).await,
    }
}

/// The main model writes the reply, streamed to the Member as it arrives.
async fn chat(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    replying_to: i64,
    subject: &Message,
) -> Result<Reply, Failure> {
    let member_id = member.id;
    let mut messages = history(subject).await?;
    messages.push(ai::Message::user(&subject.text));
    let system = format!("{COACH} {PARTNER}\n\n{TALKS_ONLY}\n\n{}", standing(member).await?);
    let generation = Generation {
        system: for_member(system, member, &Memory::of(member_id).await?),
        messages,
        tools: Vec::new(),
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let mut stream = ai.stream(&connection.credentials(), main_model, &generation).await?;

    let mut reply = String::new();
    while let Some(chunk) = stream.next().await {
        match chunk? {
            Chunk::Text(text) => {
                reply.push_str(&text);
                live::delta(member_id, replying_to, &text).await?;
            }
            Chunk::Usage(usage) => {
                AiUsage::record(
                    member_id,
                    Some(replying_to),
                    connection.provider,
                    main_model,
                    Purpose::Message,
                    usage,
                )
                .await?
            }
        }
    }

    Ok(Reply::new(reply.trim()))
}

/// Where the Member stands right now, in words the coach reads, so small talk can notice what matters.
async fn standing(member: &User) -> laravel::Result<String> {
    let now = laravel::now().timestamp();
    let today = Today::of(member).await?;
    let local = now.in_tz(&member.time_zone).map_err(laravel::Error::from)?;
    let mut lines = vec![
        "Where the Member stands right now (use it, don't recite it):".to_owned(),
        format!(
            "- It is {} on {} where the Member is. A Day runs from 4 AM to 4 AM, so the current Day is {}; count \
             \"yesterday\" or \"last week\" back from it.",
            crate::day::clock(now, &member.time_zone)?,
            local.strftime("%A %-d %B %Y"),
            today.day
        ),
    ];

    if today.kcal.target > 0 {
        lines.push(format!(
            "- Today: {} of {} kcal and {} of {} g protein eaten. {}",
            thousands(today.kcal.eaten),
            thousands(today.kcal.target),
            today.protein.eaten,
            today.protein.target,
            today.summary()
        ));
        let pace = today.pace_at(now, &member.time_zone)?;
        if pace.is_behind() {
            lines.push(format!(
                "- Behind pace for this time of day by {} kcal and {} g protein.",
                thousands(pace.kcal_behind),
                pace.protein_behind
            ));
        }
    } else {
        lines.push("- No Daily Target set yet.".to_owned());
    }

    match WeighIn::latest_of(member.id).await? {
        Some(weigh_in) => lines.push(format!(
            "- Last Weigh-in: {}, {}.",
            member.units.body_weight(weigh_in.weight_kg),
            crate::day::label(crate::day::of(weigh_in.weighed_at, &member.time_zone)?, today.day)
        )),
        None => lines.push("- No Weigh-in logged yet.".to_owned()),
    }

    if TrainingPlan::current(member.id).await?.is_some() {
        lines.push(match PlannedDay::for_day(member.id, today.day).await? {
            Some(planned) => format!(
                "- Today's Planned Day: {} ({}).",
                planned.name,
                planned
                    .exercises
                    .iter()
                    .map(|exercise| exercise.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None => "- Today is a rest day in the Training Plan.".to_owned(),
        });
    }

    Ok(lines.join("\n"))
}

async fn spent(connection: &AiConnection, message: &Message, spent: &[Spent]) -> laravel::Result<()> {
    for call in spent {
        record_usage(connection, message.user_id, message.id, &call.model, call.usage).await?;
    }

    Ok(())
}

/// Counts one call's tokens against the Member message it answers.
async fn record_usage(
    connection: &AiConnection,
    member_id: i64,
    message_id: i64,
    model: &str,
    usage: Usage,
) -> laravel::Result<()> {
    AiUsage::record(
        member_id,
        Some(message_id),
        connection.provider,
        model,
        Purpose::Message,
        usage,
    )
    .await
}

/// Adds what every coach reply follows to a system prompt: the Member's language and units, their coaching
/// instructions when they use them, and their Memories, so every answer respects them.
fn for_member(mut system: String, member: &User, memories: &[Memory]) -> String {
    system.push(' ');
    system.push_str(PERSONALITY);
    system.push_str(&format!(
        "\n\nReply in {}, whatever language the Member writes in. Give weights and heights in {}; the app's own \
         numbers are in kilograms, so convert them when you write.",
        member.language.name(),
        member.units.describe()
    ));
    if member.uses_instructions {
        if !member.about_me.is_empty() {
            system.push_str("\n\nAbout the Member, in their words: ");
            system.push_str(&member.about_me);
        }
        if !member.coach_style.is_empty() {
            system.push_str("\n\nHow the Member wants you to talk: ");
            system.push_str(&member.coach_style);
        }
    }
    if !memories.is_empty() {
        system.push_str("\n\n");
        system.push_str(MEMORIES);
        for memory in memories {
            system.push_str("\n- ");
            system.push_str(&memory.text);
        }
    }

    system
}

pub enum Failure {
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

//! How well the agent reads messages (ticket 19): a labeled set of Member messages runs through the same
//! reading the Thread uses (plain matching, the decision model, the cascade and the Question Card) on a real
//! provider, and the report gives accuracy per intent, the cascade and question rates and the cost.
//!
//! The `agent:evaluate` command runs it. Tests only ever run it on the fake AI.

use serde::Deserialize;

use crate::agent::{self, Classified, Failure, Readers, Spent};
use crate::ai::{AiClient, CatalogueModel, Credentials, JEV, Provider, default_models};
use crate::models::Intent;

/// The labeled set kept in the repository, built into the binary.
pub const LABELED_SET: &str = include_str!("../evaluation/labeled-set.json");

#[derive(Clone, Debug, Deserialize)]
pub struct Labeled {
    pub text: String,
    pub language: Language,
    /// What the message is an example of, to check every kind is covered in every language.
    pub kind: Kind,
    /// The intent the agent should read, `unclear` when it should ask, or none when only the Memory counts.
    pub intent: Option<Expected>,
    /// Whether the message states a lasting fact the agent should remember.
    #[serde(default)]
    pub memory: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    En,
    Vi,
    Mix,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::En, Language::Vi, Language::Mix];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    WeighIn,
    Meal,
    Workout,
    Correction,
    Today,
    CheckIn,
    Question,
    SmallTalk,
    TrainingPlan,
    PlannedDay,
    Suggestion,
    DailyTarget,
    Memory,
    CheckInAnswer,
    Unclear,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::WeighIn,
        Kind::Meal,
        Kind::Workout,
        Kind::Correction,
        Kind::Today,
        Kind::CheckIn,
        Kind::Question,
        Kind::SmallTalk,
        Kind::TrainingPlan,
        Kind::PlannedDay,
        Kind::Suggestion,
        Kind::DailyTarget,
        Kind::Memory,
        Kind::CheckInAnswer,
        Kind::Unclear,
    ];
}

/// What the agent should do with a message: act on an intent, or ask what it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    Intent(Intent),
    Unclear,
}

impl Expected {
    /// Every intent, then asking.
    pub fn all() -> impl Iterator<Item = Expected> {
        Intent::ALL.into_iter().map(Expected::Intent).chain([Expected::Unclear])
    }

    pub fn name(self) -> &'static str {
        match self {
            Expected::Intent(intent) => intent.key(),
            Expected::Unclear => "unclear",
        }
    }
}

impl<'de> Deserialize<'de> for Expected {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        if key == "unclear" {
            return Ok(Expected::Unclear);
        }

        Intent::from_key(&key)
            .map(Expected::Intent)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown intent `{key}`")))
    }
}

pub fn parse_set(json: &str) -> Result<Vec<Labeled>, serde_json::Error> {
    serde_json::from_str(json)
}

/// The two ways a Member can connect their AI (ADR 0001, ADR 0002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// OpenRouter, with Jev deciding and the main model taking over when Jev is unsure.
    Jev,
    /// DeepSeek alone: the main model decides too, so nothing cascades.
    DeepSeekOnly,
}

impl Path {
    pub fn name(self) -> &'static str {
        match self {
            Path::Jev => "Jev path (OpenRouter)",
            Path::DeepSeekOnly => "DeepSeek-only path",
        }
    }

    pub fn provider(self) -> Provider {
        match self {
            Path::Jev => Provider::OpenRouter,
            Path::DeepSeekOnly => Provider::DeepSeek,
        }
    }

    /// The readers a new connection on this path starts with, unless `main_model` names another.
    pub fn readers(self, key: &str, catalogue: &[CatalogueModel], main_model: Option<&str>) -> Option<Readers> {
        let credentials = Credentials::new(self.provider(), key);
        let main_model = match main_model {
            Some(model) => model.to_owned(),
            None => default_models(self.provider(), catalogue).1?,
        };
        let decision_model = match self {
            Path::Jev => JEV.to_owned(),
            Path::DeepSeekOnly => main_model.clone(),
        };

        Some(Readers {
            decision: credentials.clone(),
            decision_model,
            main: credentials,
            main_model,
        })
    }
}

/// How the agent read one labeled message.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub labeled: Labeled,
    /// Plain matching read it, with no model.
    pub plain: bool,
    pub read: Classified,
    pub cascaded: bool,
    pub remembered: bool,
    pub spent: Vec<Spent>,
}

impl Outcome {
    pub fn asked(&self) -> bool {
        matches!(self.read, Classified::Unsure(_))
    }

    /// Whether the agent did what the label expects; `None` when the label scores no intent.
    pub fn correct(&self) -> Option<bool> {
        Some(match (self.labeled.intent?, &self.read) {
            (Expected::Unclear, read) => matches!(read, Classified::Unsure(_)),
            (Expected::Intent(expected), Classified::Sure(intent)) => expected == *intent,
            (Expected::Intent(_), Classified::Unsure(_)) => false,
        })
    }

    /// What the agent did, in the label's words.
    pub fn read_as(&self) -> &'static str {
        match &self.read {
            Classified::Sure(intent) => intent.key(),
            Classified::Unsure(_) => "asked",
        }
    }
}

/// Reads one message as the Thread does, without acting on it: nothing is logged and no Memory is saved.
pub async fn read(ai: &dyn AiClient, readers: &Readers, labeled: Labeled) -> Result<Outcome, Failure> {
    // No Member, so no Exercises are known yet: a workout in plain notation still goes to the model.
    if let Some(intent) = agent::read_plainly(0, &labeled.text).await? {
        return Ok(Outcome {
            labeled,
            plain: true,
            read: Classified::Sure(intent),
            cascaded: false,
            remembered: false,
            spent: Vec::new(),
        });
    }

    let reading = agent::classify(ai, readers, &labeled.text, None, None).await?;
    let memory = agent::states_a_fact(ai, readers, &labeled.text).await?;

    Ok(Outcome {
        labeled,
        plain: false,
        read: reading.value,
        cascaded: reading.cascaded,
        remembered: memory.value,
        spent: reading.spent.into_iter().chain(memory.spent).collect(),
    })
}

/// One row of the report: how often the agent got an intent (or a Memory) right.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub label: String,
    pub messages: usize,
    pub correct: usize,
}

impl Score {
    pub fn accuracy(&self) -> f64 {
        ratio(self.correct, self.messages)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub messages: usize,
    pub scores: Vec<Score>,
    /// Every scored message, across intents.
    pub overall: Score,
    pub memory: Score,
    /// Messages that stated no lasting fact but were remembered anyway.
    pub false_memories: usize,
    pub plain_rate: f64,
    pub cascade_rate: f64,
    pub question_rate: f64,
    /// US dollars for 1,000 messages like these, reading only (the replies are not generated).
    pub cost_per_thousand: f64,
    /// Some calls ran on a model with no published price, so the cost leaves them out.
    pub partly_priced: bool,
}

impl Report {
    pub fn of(outcomes: &[Outcome], catalogue: &[CatalogueModel]) -> Self {
        let scores: Vec<Score> = Expected::all()
            .filter_map(|expected| {
                let scored: Vec<bool> = outcomes
                    .iter()
                    .filter(|outcome| outcome.labeled.intent == Some(expected))
                    .filter_map(Outcome::correct)
                    .collect();
                (!scored.is_empty()).then(|| Score {
                    label: expected.name().to_owned(),
                    messages: scored.len(),
                    correct: scored.iter().filter(|correct| **correct).count(),
                })
            })
            .collect();
        let overall = Score {
            label: "overall".into(),
            messages: scores.iter().map(|score| score.messages).sum(),
            correct: scores.iter().map(|score| score.correct).sum(),
        };

        let stating: Vec<&Outcome> = outcomes.iter().filter(|outcome| outcome.labeled.memory).collect();
        let memory = Score {
            label: "memory".into(),
            messages: stating.len(),
            correct: stating.iter().filter(|outcome| outcome.remembered).count(),
        };
        let false_memories = outcomes
            .iter()
            .filter(|outcome| !outcome.labeled.memory && outcome.remembered)
            .count();

        let mut partly_priced = false;
        let mut cost = 0.0;
        for spent in outcomes.iter().flat_map(|outcome| &outcome.spent) {
            let priced = catalogue
                .iter()
                .find(|model| model.id == spent.model)
                .and_then(|model| model.cost_of(&spent.usage))
                .or(spent.usage.cost);
            match priced {
                Some(priced) => cost += priced,
                None => partly_priced = true,
            }
        }

        let count = |keep: fn(&Outcome) -> bool| outcomes.iter().filter(|outcome| keep(outcome)).count();
        let messages = outcomes.len();

        Self {
            messages,
            scores,
            overall,
            memory,
            false_memories,
            plain_rate: ratio(count(|outcome| outcome.plain), messages),
            cascade_rate: ratio(count(|outcome| outcome.cascaded), messages),
            question_rate: ratio(count(Outcome::asked), messages),
            cost_per_thousand: if messages == 0 {
                0.0
            } else {
                cost / messages as f64 * 1000.0
            },
            partly_priced,
        }
    }
}

fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 / whole as f64 }
}

pub fn percent(ratio: f64) -> String {
    format!("{:.1}%", ratio * 100.0)
}

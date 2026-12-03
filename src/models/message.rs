use laravel::db::Json;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::models::CheckInKind;

/// One message in a Member's Thread, from the Member or from the agent.
#[model]
pub struct Message {
    pub id: i64,
    pub user_id: i64,
    pub author: Author,
    pub text: String,
    pub status: Status,
    pub reply_to_id: Option<i64>,
    pub intent: Option<Intent>,
    pub about_id: Option<i64>,
    #[default]
    pub cards: Json<Vec<Card>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Message {
    /// The Member's latest messages, oldest first.
    pub async fn thread_of(member_id: i64, limit: u64) -> laravel::Result<Vec<Self>> {
        let mut messages = Self::query()
            .filter(Self::user_id.eq(member_id))
            .order_by(Self::id.desc())
            .limit(limit)
            .get()
            .await?;
        messages.reverse();

        Ok(messages)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    Member,
    Agent,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    Done,
    Failed,
}

/// What a Member message is about (ADR 0002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    WeighIn,
    Meal,
    Workout,
    Correction,
    CheckIn,
    Question,
    SmallTalk,
}

impl Intent {
    pub const ALL: [Intent; 7] = [
        Intent::WeighIn,
        Intent::Meal,
        Intent::Workout,
        Intent::Correction,
        Intent::CheckIn,
        Intent::Question,
        Intent::SmallTalk,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Intent::WeighIn => "weigh_in",
            Intent::Meal => "meal",
            Intent::Workout => "workout",
            Intent::Correction => "correction",
            Intent::CheckIn => "check_in",
            Intent::Question => "question",
            Intent::SmallTalk => "small_talk",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|intent| intent.key() == key)
    }

    /// What the decision model reads for this option.
    pub fn description(self) -> &'static str {
        match self {
            Intent::WeighIn => "The Member reports their body weight.",
            Intent::Meal => "The Member reports food or drink they had or are about to have.",
            Intent::Workout => "The Member reports exercises, sets or a training session.",
            Intent::Correction => "The Member wants to change, delete or undo something already logged.",
            Intent::CheckIn => {
                "The Member asks to be reminded or checked on at a later time, or mentions something worth asking \
                 about later, such as an injury, feeling ill or a missed session."
            }
            Intent::Question => "The Member asks a question about food, training, progress or the app.",
            Intent::SmallTalk => "Greetings, thanks or chat that logs nothing.",
        }
    }

    /// The answer button on a Question Card.
    pub fn label(self) -> &'static str {
        match self {
            Intent::WeighIn => "My weight",
            Intent::Meal => "A meal",
            Intent::Workout => "A workout",
            Intent::Correction => "Fix a log",
            Intent::CheckIn => "A reminder",
            Intent::Question => "A question",
            Intent::SmallTalk => "Just chatting",
        }
    }
}

/// A typed block that follows an agent reply. Cards are data, so any Channel can draw them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Card {
    WeighIn(WeighInCard),
    Question(QuestionCard),
    CheckIn(CheckInCard),
    Confirm(ConfirmCard),
}

// serde's derived tagged-enum decoding buffers numbers as maps under serde_json's arbitrary_precision, so read the tag by hand...
impl<'de> Deserialize<'de> for Card {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let kind = value
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();

        match kind {
            "weigh_in" => serde_json::from_value(value).map(Card::WeighIn),
            "question" => serde_json::from_value(value).map(Card::Question),
            "check_in" => serde_json::from_value(value).map(Card::CheckIn),
            "confirm" => serde_json::from_value(value).map(Card::Confirm),
            other => return Err(de::Error::custom(format!("unknown card type `{other}`"))),
        }
        .map_err(de::Error::custom)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeighInCard {
    pub activity_id: i64,
    pub weight_kg: f64,
    pub weighed_at: Timestamp,
    /// "06:52" in the Member's time zone.
    pub time: String,
    pub day: civil::Date,
    pub average_7d: f64,
    pub change_week: Option<f64>,
    #[serde(default)]
    pub undone: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionCard {
    pub question: String,
    pub hint: String,
    pub options: Vec<QuestionOption>,
    /// The Member message the question is about.
    pub about_id: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    pub intent: Intent,
}

/// Marks a message the agent started on its own at a time the Member set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckInCard {
    pub check_in_id: i64,
    pub kind: CheckInKind,
    /// "Weigh-in reminder · 07:00".
    pub kicker: String,
    /// Set when a newer Check-in of the same kind replaced this one before the Member answered.
    #[serde(default)]
    pub superseded: bool,
}

/// Asks before a repeating Check-in starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfirmCard {
    pub check_in_id: i64,
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub state: ConfirmState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmState {
    #[default]
    Pending,
    Confirmed,
    Cancelled,
}

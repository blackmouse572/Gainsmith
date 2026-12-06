use laravel::db::Json;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::models::{CheckInKind, DayOutline, ExerciseTarget, FoodItem, ReviewStatus, Slot, WeeklyReview};
use crate::today::Progress;

/// One message in a Member's Thread, from the Member or from the agent.
#[model]
pub struct Message {
    pub id: i64,
    pub user_id: i64,
    pub author: Author,
    pub text: String,
    /// A photo sent with the message, on the private disk. Cleared when the Meal read from it is undone.
    pub photo_path: Option<String>,
    pub status: Status,
    pub reply_to_id: Option<i64>,
    pub intent: Option<Intent>,
    pub about_id: Option<i64>,
    #[default]
    pub cards: Json<Vec<Card>>,
    /// The provider refused the Member's key; the message runs again once the key works.
    #[default]
    pub awaiting_key: bool,
    /// A message sent while the agent worked on this one, folded into its turn instead of queued behind it.
    pub steers_id: Option<i64>,
    /// The other side's emoji: the Member's on an agent message, the agent's on a Member message.
    pub reaction: Option<String>,
    /// The earlier moment the Member picked in the composer: what this message logs happened then.
    pub logged_at: Option<Timestamp>,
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

    /// The Member's messages kept back by a key failure, oldest first.
    pub async fn awaiting_key_of(member_id: i64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::awaiting_key.eq(true))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// The Member's message the agent is still working on, which a new message steers instead of queueing.
    pub async fn running_of(member_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(member_id))
            .filter(Self::author.eq(Author::Member))
            .filter(Self::status.eq(Status::Pending))
            .filter(Self::steers_id.is_null())
            .order_by(Self::id.desc())
            .first()
            .await
    }

    /// The messages sent to steer this one, oldest first, in any status.
    pub async fn steers(&self) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::steers_id.eq(self.id))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// The agent's replies to this message.
    pub async fn replies(&self) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::reply_to_id.eq(self.id))
            .filter(Self::author.eq(Author::Agent))
            .get()
            .await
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
    /// The Member stopped the agent before it replied.
    Stopped,
}

/// What a Member message is about (ADR 0002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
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
}

impl Intent {
    pub const ALL: [Intent; 12] = [
        Intent::WeighIn,
        Intent::Meal,
        Intent::Workout,
        Intent::Correction,
        Intent::Today,
        Intent::CheckIn,
        Intent::Question,
        Intent::SmallTalk,
        Intent::TrainingPlan,
        Intent::PlannedDay,
        Intent::Suggestion,
        Intent::DailyTarget,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Intent::WeighIn => "weigh_in",
            Intent::Meal => "meal",
            Intent::Workout => "workout",
            Intent::Correction => "correction",
            Intent::Today => "today",
            Intent::CheckIn => "check_in",
            Intent::Question => "question",
            Intent::SmallTalk => "small_talk",
            Intent::TrainingPlan => "training_plan",
            Intent::PlannedDay => "planned_day",
            Intent::Suggestion => "suggestion",
            Intent::DailyTarget => "daily_target",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|intent| intent.key() == key)
    }

    /// Acting on it saves or changes something, so a misread is worth a question first.
    pub fn writes(self) -> bool {
        !matches!(
            self,
            Intent::Today | Intent::Question | Intent::SmallTalk | Intent::PlannedDay | Intent::Suggestion
        )
    }

    /// What the decision model reads for this option.
    pub fn description(self) -> &'static str {
        match self {
            Intent::WeighIn => "The Member reports their body weight.",
            Intent::Meal => "The Member reports food or drink they had or are about to have.",
            Intent::Workout => "The Member reports exercises, sets or a training session.",
            Intent::Correction => {
                "The Member wants to change, delete, undo or move to another time something already logged."
            }
            Intent::Today => "The Member asks how they are doing today or how much is left of their Daily Target.",
            Intent::CheckIn => {
                "The Member asks to be reminded or checked on at a later time, or mentions something worth asking \
                 about later, such as an injury, feeling ill or a missed session."
            }
            Intent::Question => {
                "The Member asks a question about food, training, progress or the app, or asks for advice or to \
                 research or look something up."
            }
            Intent::SmallTalk => "Greetings, thanks or chat that logs nothing.",
            Intent::TrainingPlan => {
                "The Member shares a new Training Plan from their PT, or asks to replace or change their plan."
            }
            Intent::PlannedDay => "The Member asks what is planned for today or another day of their Training Plan.",
            Intent::Suggestion => "The Member asks what to eat or drink next, or for meal or snack ideas.",
            Intent::DailyTarget => {
                "The Member asks to change their Daily Target (calories or protein a day), or shares new numbers \
                 from their PT."
            }
        }
    }

    /// The answer button on a Question Card.
    pub fn label(self) -> &'static str {
        match self {
            Intent::WeighIn => "My weight",
            Intent::Meal => "A meal",
            Intent::Workout => "A workout",
            Intent::Correction => "Fix a log",
            Intent::Today => "How I'm doing",
            Intent::CheckIn => "A reminder",
            Intent::Question => "A question",
            Intent::SmallTalk => "Just chatting",
            Intent::TrainingPlan => "A new plan",
            Intent::PlannedDay => "Today's plan",
            Intent::Suggestion => "What to eat",
            Intent::DailyTarget => "My target",
        }
    }
}

/// A typed block that follows an agent reply. Cards are data, so any Channel can draw them.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Card {
    WeighIn(WeighInCard),
    Workout(WorkoutCard),
    Meal(MealCard),
    Today(TodayCard),
    Question(QuestionCard),
    Plan(PlanCard),
    PlannedDay(PlannedDayCard),
    Remembered(RememberedCard),
    CheckIn(CheckInCard),
    Confirm(ConfirmCard),
    FixAiKey(FixAiKeyCard),
    WeeklyReview(WeeklyReviewCard),
    Suggestion(SuggestionCard),
    FollowUp(FollowUpCard),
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
            "workout" => serde_json::from_value(value).map(Card::Workout),
            "meal" => serde_json::from_value(value).map(Card::Meal),
            "today" => serde_json::from_value(value).map(Card::Today),
            "question" => serde_json::from_value(value).map(Card::Question),
            "plan" => serde_json::from_value(value).map(Card::Plan),
            "planned_day" => serde_json::from_value(value).map(Card::PlannedDay),
            "remembered" => serde_json::from_value(value).map(Card::Remembered),
            "check_in" => serde_json::from_value(value).map(Card::CheckIn),
            "confirm" => serde_json::from_value(value).map(Card::Confirm),
            "fix_ai_key" => serde_json::from_value(value).map(Card::FixAiKey),
            "weekly_review" => serde_json::from_value(value).map(Card::WeeklyReview),
            "suggestion" => serde_json::from_value(value).map(Card::Suggestion),
            "follow_up" => serde_json::from_value(value).map(Card::FollowUp),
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
    /// The local moment, "2026-12-04T07:30", for Change time. Set each time the Thread loads.
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub undone: bool,
}

impl Card {
    /// The Activity item behind a Card that logged an Entry, so Undo can find it.
    pub fn activity_id(&self) -> Option<i64> {
        match self {
            Card::WeighIn(card) => Some(card.activity_id),
            Card::Workout(card) => Some(card.activity_id),
            Card::Meal(card) => Some(card.activity_id),
            Card::Today(_)
            | Card::Question(_)
            | Card::Remembered(_)
            | Card::Plan(_)
            | Card::PlannedDay(_)
            | Card::CheckIn(_)
            | Card::Confirm(_)
            | Card::FixAiKey(_)
            | Card::WeeklyReview(_)
            | Card::Suggestion(_)
            | Card::FollowUp(_) => None,
        }
    }

    pub fn mark_undone(&mut self, undone: bool) {
        match self {
            Card::WeighIn(card) => card.undone = undone,
            Card::Workout(card) => card.undone = undone,
            Card::Meal(card) => card.undone = undone,
            Card::Today(_)
            | Card::Question(_)
            | Card::Remembered(_)
            | Card::Plan(_)
            | Card::PlannedDay(_)
            | Card::CheckIn(_)
            | Card::Confirm(_)
            | Card::FixAiKey(_)
            | Card::WeeklyReview(_)
            | Card::Suggestion(_)
            | Card::FollowUp(_) => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkoutCard {
    pub activity_id: i64,
    pub workout_id: i64,
    /// "18:20" in the Member's time zone.
    pub time: String,
    pub day: civil::Date,
    pub exercises: Vec<WorkoutCardExercise>,
    pub note: Option<String>,
    /// How the Workout compares with the Planned Day for its Day, when the Member has a Training Plan.
    #[serde(default)]
    pub planned: Option<PlannedProgress>,
    /// The local moment, "2026-12-04T07:30", for Change time. Set each time the Thread loads.
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub undone: bool,
}

/// Planned against done: which of the Planned Day's exercises the Workout covered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannedProgress {
    pub day_name: String,
    pub done: usize,
    pub total: usize,
    /// Planned exercises not done yet today, with their planned sets.
    pub remaining: Vec<ExerciseTarget>,
}

/// A Meal as it was logged. Pages refresh its Food Items from the Meal, so edits and Undo show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MealCard {
    pub activity_id: i64,
    pub meal_id: i64,
    pub slot: Slot,
    /// "12:41" in the Member's time zone.
    pub time: String,
    pub items: Vec<FoodItemView>,
    /// The plate photo the Meal was read from, served only to its Member.
    #[serde(default)]
    pub photo_url: Option<String>,
    /// Some Food Item is still a best guess. Read from the Food Items each time the Thread loads.
    #[serde(default)]
    pub low_confidence: bool,
    /// The local moment, "2026-12-04T07:30", for Change time. Set each time the Thread loads.
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub undone: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkoutCardExercise {
    pub exercise_id: i64,
    pub name: String,
    /// The Exercise was created by this Workout.
    pub new: bool,
    pub sets: Vec<WorkoutCardSet>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkoutCardSet {
    pub weight_kg: Option<f64>,
    pub reps: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoodItemView {
    pub id: i64,
    pub name: String,
    pub amount: String,
    pub calories: i64,
    pub protein_g: f64,
    #[serde(default)]
    pub low_confidence: bool,
}

impl From<&FoodItem> for FoodItemView {
    fn from(item: &FoodItem) -> Self {
        Self {
            id: item.id,
            name: item.name.clone(),
            amount: item.amount.clone(),
            calories: item.calories,
            protein_g: item.protein_g,
            low_confidence: item.low_confidence,
        }
    }
}

/// Where the Member stands on a Day. Pages fill in the current totals, so it always matches the Meals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TodayCard {
    pub day: civil::Date,
    #[serde(default, skip_deserializing)]
    pub kcal: Option<Progress>,
    #[serde(default, skip_deserializing)]
    pub protein: Option<Progress>,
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

/// A Training Plan read from the Member's message, waiting for Confirm before it replaces the current one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanCard {
    pub training_plan_id: i64,
    pub name: String,
    /// "Replaces Push / Pull / Legs", when there is a plan to replace.
    pub replaces: Option<String>,
    pub days: Vec<DayOutline>,
    /// Read from the database each time the Thread loads.
    #[serde(default)]
    pub state: PlanCardState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanCardState {
    #[default]
    Pending,
    Saved,
    Replaced,
    Cancelled,
}

/// The Planned Day for a Day, answering "What's today?".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannedDayCard {
    pub day: civil::Date,
    pub plan_name: String,
    pub planned_day: DayOutline,
}

/// The note that something the Member said is saved as a Memory, with a link to Context.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RememberedCard {
    pub memory_id: i64,
    pub text: String,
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

/// The provider rejected the key or ran out of credit. Links to Settings; the message is kept to retry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FixAiKeyCard {
    pub title: String,
    pub text: String,
    /// The Member message waiting for a working key.
    pub message_id: i64,
    /// The key works again and the message has been sent back to the agent.
    #[serde(default)]
    pub fixed: bool,
}

/// The Sunday look back at the Member's week. The numbers are fixed when it posts; `state` is read from the
/// Weekly Review each time the Thread loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeeklyReviewCard {
    pub weekly_review_id: i64,
    /// "Weekly Review · Week 3".
    pub kicker: String,
    pub title: String,
    pub status: ReviewStatus,
    pub starts_on: civil::Date,
    pub ends_on: civil::Date,
    /// This week's average Weigh-in against last week's.
    pub change_kg: Option<f64>,
    /// Days with a Meal logged; the averages cover only these.
    pub logged_days: i64,
    pub calories: Progress,
    pub protein: Progress,
    pub workouts: i64,
    pub planned_workouts: Option<i64>,
    /// The Daily Target calories it proposes, from and to.
    pub proposal: Option<TargetChange>,
    #[serde(default)]
    pub state: ProposalState,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TargetChange {
    pub from: i64,
    pub to: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    /// Nothing proposed, or waiting for Apply or Keep as is.
    #[default]
    Pending,
    Applied,
    Kept,
    /// Applied, then undone from Activity.
    Undone,
    /// The Daily Target changed since, so this proposal no longer applies.
    Outdated,
}

impl WeeklyReviewCard {
    pub fn of(review: &WeeklyReview) -> Self {
        Self {
            weekly_review_id: review.id,
            kicker: format!("Weekly Review · Week {}", review.week),
            title: review.title(),
            status: review.status,
            starts_on: review.starts_on,
            ends_on: review.ends_on,
            change_kg: review.change_kg,
            logged_days: review.logged_days,
            calories: Progress {
                eaten: review.average_calories,
                target: review.target_calories,
            },
            protein: Progress {
                eaten: review.average_protein_g,
                target: review.target_protein_g,
            },
            workouts: review.workouts,
            planned_workouts: review.planned_workouts,
            proposal: review.proposed_calories.map(|to| TargetChange {
                from: review.target_calories,
                to,
            }),
            state: ProposalState::Pending,
        }
    }
}

/// What to eat next to close the Day's gap, each food loggable as a Meal with one tap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuggestionCard {
    pub slot: Slot,
    /// "15:04" in the Member's time zone.
    pub time: String,
    /// The gap the foods close, like "400 kcal behind pace".
    pub title: String,
    /// Why these foods: the Memories and budget they respect.
    pub why: String,
    pub foods: Vec<SuggestedFood>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuggestedFood {
    pub name: String,
    pub amount: String,
    pub calories: i64,
    pub protein_g: f64,
    /// The Activity item of the Meal that Log it recorded.
    #[serde(default)]
    pub activity_id: Option<i64>,
    /// Read from the Activity item each time the Thread loads, so an undone Meal can be logged again.
    #[serde(default)]
    pub logged: bool,
}

/// The one short question asked about a low-confidence Meal. The Member's next message closes it, answered or not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FollowUpCard {
    pub meal_id: i64,
    pub question: String,
    /// Up to four quick answers; the Member may type instead.
    pub options: Vec<String>,
    /// Read from the Meal each time the Thread loads.
    #[serde(default)]
    pub closed: bool,
}

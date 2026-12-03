use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::onboarding;
use crate::models::{Memory, MemorySource, User};
use crate::onboarding::Step;

const LOVES: &str = "Loves ";
const AVOIDS: &str = "Avoids ";

/// Foods most Members pick, offered as chips. The Member's own picks are added beside them.
const SUGGESTED_LOVES: [&str; 9] = [
    "Cơm tấm sườn",
    "Phở bò",
    "Bánh mì trứng",
    "Xôi gà",
    "Bún bò Huế",
    "Hủ tiếu",
    "Bò kho",
    "Sữa chua",
    "Chuối",
];
const SUGGESTED_AVOIDS: [&str; 4] = ["Lòng (offal)", "Fresh milk", "Seafood", "Đậu phụ"];

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFoodPreferences {
    #[validate(max_items(30), distinct, each(required, max_length(60)))]
    loves: Option<Vec<String>>,
    #[validate(max_items(30), distinct, each(required, max_length(60)))]
    avoids: Option<Vec<String>>,
    #[validate(max_length(140).message("Keep it under 140 characters. Add more later in the Thread."))]
    note: Option<String>,
}

/// What the Member answered last time, rebuilt from the Memories this step saved.
#[derive(Debug, Default, Serialize)]
struct Answers {
    loves: Vec<String>,
    avoids: Vec<String>,
    note: Option<String>,
}

impl Answers {
    fn from_memories(memories: Vec<Memory>) -> Self {
        let mut answers = Self::default();
        for memory in memories {
            if let Some(food) = memory.text.strip_prefix(LOVES) {
                answers.loves.push(food.to_owned());
            } else if let Some(food) = memory.text.strip_prefix(AVOIDS) {
                answers.avoids.push(food.to_owned());
            } else {
                answers.note = Some(memory.text);
            }
        }
        answers
    }
}

pub async fn edit(member: Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("What do you like to eat?"));

    let answers = Answers::from_memories(Memory::from_onboarding(member.id).await?);

    Ok(inertia::render(
        "onboarding/FoodPreferences",
        props! {
            progress => Step::FoodPreferences.progress(),
            suggested_loves => with_picks(&SUGGESTED_LOVES, &answers.loves),
            suggested_avoids => with_picks(&SUGGESTED_AVOIDS, &answers.avoids),
            answers => answers,
        },
    ))
}

/// Saves each picked food, and the note, as a Memory. Answering again replaces this step's Memories.
/// Picking nothing skips the step.
pub async fn update(
    member: Authenticated<User>,
    Valid(form): Valid<UpdateFoodPreferences>,
) -> laravel::Result<Redirect> {
    Memory::query()
        .filter(Memory::user_id.eq(member.id))
        .filter(Memory::source.eq(MemorySource::Onboarding))
        .delete()
        .await?;

    let loves = form
        .loves
        .unwrap_or_default()
        .into_iter()
        .map(|food| format!("{LOVES}{}", food.trim()));
    let avoids = form
        .avoids
        .unwrap_or_default()
        .into_iter()
        .map(|food| format!("{AVOIDS}{}", food.trim()));
    let note = form
        .note
        .map(|note| note.trim().to_owned())
        .filter(|note| !note.is_empty());

    for text in loves.chain(avoids).chain(note) {
        create!(Memory {
            user_id: member.id,
            text,
            source: MemorySource::Onboarding,
        })
        .await?;
    }

    onboarding::show(member).await
}

fn with_picks(suggested: &[&str], picked: &[String]) -> Vec<String> {
    let mut foods: Vec<String> = suggested.iter().map(|food| (*food).to_owned()).collect();
    for food in picked {
        if !foods.contains(food) {
            foods.push(food.clone());
        }
    }
    foods
}

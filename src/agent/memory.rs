//! Lasting facts the Member states in the Thread become Memories (ADR 0002: the decision model decides
//! whether a message states one, the main model words it).

use laravel::model::create;
use serde_json::json;

use super::{CONFIDENT, Failure, Readers, Reading, cascade, record_usage, spent};
use crate::ai::{self, AiClient, AiError, Decision, Generation, Tool};
use crate::models::{Activity, AiConnection, Memory, MemorySource, Message, RememberedCard, Subject, User};

const REMEMBER: &str = "remember";

/// Saves what the message states as new Memories, or nothing when it states no lasting fact. The calls are
/// counted against `asked`, the message being answered.
pub async fn remember(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    asked: &Message,
    message: &Message,
) -> Result<Vec<RememberedCard>, Failure> {
    let text = message.text.as_str();
    let reading = states_a_fact(ai, &Readers::of(connection), text).await?;
    spent(connection, asked, &reading.spent).await?;
    if !reading.value {
        return Ok(Vec::new());
    }

    let known = Memory::of(member.id).await?;
    let generation = Generation {
        system: instructions(&known),
        messages: vec![ai::Message::user(text)],
        tools: vec![remember_tool()],
        ..Generation::default()
    };
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let generated = ai.generate(&connection.credentials(), main_model, &generation).await?;
    record_usage(connection, asked.user_id, asked.id, main_model, generated.usage).await?;

    let mut saved: Vec<Memory> = Vec::new();
    for fact in generated
        .tool_calls
        .iter()
        .filter(|call| call.name == REMEMBER)
        .flat_map(|call| facts(&call.arguments))
    {
        let fact = fact.chars().take(Memory::LONGEST).collect::<String>();
        if known.iter().chain(&saved).any(|memory| same(&memory.text, &fact)) {
            continue;
        }
        let memory = create!(Memory {
            user_id: member.id,
            text: fact,
            source: MemorySource::Thread,
        })
        .await?;
        create!(Activity {
            user_id: member.id,
            message_id: Some(message.id),
            subject_type: Subject::Memory,
            subject_id: memory.id,
            summary: format!("Saved a Memory: {}", memory.text),
        })
        .await?;
        saved.push(memory);
    }

    Ok(saved
        .into_iter()
        .map(|memory| RememberedCard {
            memory_id: memory.id,
            text: memory.text,
        })
        .collect())
}

/// Whether the message states a lasting fact. Only a confident yes counts: a Memory is never a guess.
pub async fn states_a_fact(ai: &dyn AiClient, readers: &Readers, text: &str) -> Result<Reading<bool>, AiError> {
    let decision = Decision::new("Does the Member's message state a lasting fact about themselves?")
        .context(text)
        .option(
            "nothing",
            "Logs, questions, greetings, thanks and passing remarks about today.",
        )
        .option(
            "memory",
            "A lasting fact the Member states: a food dislike or allergy, an injury, their schedule, \
             their budget, or an instruction from their PT.",
        );

    let reading = cascade(ai, readers, &decision).await?;

    Ok(Reading {
        value: reading
            .value
            .is_some_and(|decided| decided.confidence() >= CONFIDENT && decided.choice == "memory"),
        cascaded: reading.cascaded,
        spent: reading.spent,
    })
}

fn instructions(known: &[Memory]) -> String {
    let mut system = String::from(
        "You keep the Memories of a gym tracker Member: lasting facts they stated, such as food dislikes, \
         allergies, injuries, schedule, budget and instructions from their PT. Call `remember` with each \
         lasting fact the Member's message states, as a short note in the Member's language \
         (\"Doesn't eat beef\", \"PT: no deadlifts until January\"). Save only what the Member said, never a guess. \
         Leave out facts already known.",
    );
    if !known.is_empty() {
        system.push_str("\n\nAlready known:");
        for memory in known {
            system.push_str("\n- ");
            system.push_str(&memory.text);
        }
    }

    system
}

fn remember_tool() -> Tool {
    Tool {
        name: REMEMBER.into(),
        description: "Saves lasting facts the Member stated as Memories.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "facts": {
                    "type": "array",
                    "items": { "type": "string", "maxLength": Memory::LONGEST },
                },
            },
            "required": ["facts"],
        }),
    }
}

fn facts(arguments: &serde_json::Value) -> Vec<String> {
    arguments["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|fact| fact.as_str())
        .map(|fact| fact.trim().to_owned())
        .filter(|fact| !fact.is_empty())
        .collect()
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

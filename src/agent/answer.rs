//! Answers a Member's question about their own history from real Entries: the main model calls the read-only
//! data tools until it has the numbers, then writes the reply.

use super::{Failure, Reply, data, live, record_usage, with_memories};
use crate::ai::{self, AiClient, Generation};
use crate::day;
use crate::models::{AiConnection, Memory, User};

/// Rounds of tool calls before the model must answer with what it has.
const MOST_LOOK_UPS: usize = 4;

pub async fn question(
    ai: &dyn AiClient,
    connection: &AiConnection,
    member: &User,
    replying_to: i64,
    text: &str,
) -> Result<Reply, Failure> {
    let credentials = connection.credentials();
    let main_model = connection.main_model.as_deref().unwrap_or_default();
    let mut generation = Generation {
        system: with_memories(instructions(member)?, &Memory::of(member.id).await?),
        messages: vec![ai::Message::user(text)],
        tools: data::tools(),
    };

    for _ in 0..MOST_LOOK_UPS {
        let generated = ai.generate(&credentials, main_model, &generation).await?;
        record_usage(connection, member.id, replying_to, main_model, generated.usage).await?;
        if generated.tool_calls.is_empty() {
            return finish(member.id, replying_to, &generated.text).await;
        }

        generation
            .messages
            .push(ai::Message::calling(&generated.text, generated.tool_calls.clone()));
        for call in &generated.tool_calls {
            let result = data::look_up(member, call).await?;
            generation.messages.push(ai::Message::tool_result(call, &result));
        }
    }

    generation.tools.clear();
    let generated = ai.generate(&credentials, main_model, &generation).await?;
    record_usage(connection, member.id, replying_to, main_model, generated.usage).await?;
    finish(member.id, replying_to, &generated.text).await
}

async fn finish(member_id: i64, replying_to: i64, text: &str) -> Result<Reply, Failure> {
    let text = match text.trim() {
        "" => "I couldn't work that out from your logs. Try asking another way.",
        text => text,
    };
    live::delta(member_id, replying_to, text).await?;

    Ok(Reply::new(text))
}

fn instructions(member: &User) -> laravel::Result<String> {
    let today = day::of(laravel::now().timestamp(), &member.time_zone)?;

    Ok(format!(
        "You are Gainsmith, a friendly coach in a gym tracker that helps a skinny Member gain weight. \
The Member is asking about their own history. Today is {weekday} {today}; a Day runs from 4 AM to 4 AM. \
Use the tools to look up every number you give, and never estimate, guess or invent one. \
When a tool finds nothing, say plainly that there isn't enough logged to answer, and what to log. \
Weigh-ins, Meals and Food Items, Workouts with their sets, and the Training Plan can all be looked up. \
Turn words like \"yesterday\" or \"last week\" into Days counted back from today. \
Answer in one to three short sentences, in the language the Member wrote in, with weights in kg to one decimal \
and calories and protein as whole numbers.",
        weekday = today.strftime("%A"),
    ))
}

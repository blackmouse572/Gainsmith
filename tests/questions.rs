mod support;

use std::sync::Arc;

use app::ai::{AiClient, FakeAi, Generated, Role, ToolCall};
use app::models::{Activity, Memory, MemorySource, Message, User, WeighIn};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use support::onboarded_member;

/// 08:00 on Thursday 3 December in Ho Chi Minh City.
const NOW: &str = "2026-12-03T01:00:00Z";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// The decision model reads a question, then the main model calls one tool and answers.
fn answering(tool: &str, arguments: Value, answer: &str) -> FakeAi {
    FakeAi::new()
        .decides("question", 0.95)
        .replies(calling(tool, arguments))
        .replies(Generated {
            text: answer.into(),
            ..Generated::default()
        })
}

fn calling(tool: &str, arguments: Value) -> Generated {
    Generated {
        tool_calls: vec![ToolCall {
            id: "call_1".into(),
            name: tool.into(),
            arguments,
        }],
        ..Generated::default()
    }
}

async fn weighed(member: &User, weight_kg: f64, at: &str) -> laravel::Result<()> {
    create!(WeighIn {
        user_id: member.id,
        weight_kg,
        weighed_at: at.parse::<Timestamp>()?,
    })
    .await?;

    Ok(())
}

/// Onboarded at NOW (58.5 kg), with earlier readings at 07:00 local time.
async fn member_with_history() -> laravel::Result<User> {
    let member = onboarded_member().await?;
    weighed(&member, 57.2, "2026-11-03T00:00:00Z").await?;
    weighed(&member, 58.0, "2026-11-26T00:00:00Z").await?;
    weighed(&member, 58.3, "2026-12-01T00:00:00Z").await?;

    Ok(member)
}

async fn ask(app: &Application, member: &User, question: &str) -> laravel::Result<Message> {
    app.post("/thread/messages")
        .acting_as(member)
        .from("/")
        .form([("text", question)])
        .await
        .assert_redirect_to("/");

    let asked = Message::first_where(Message::text.eq(question))
        .await?
        .expect("question");
    Ok(Message::first_where(Message::reply_to_id.eq(asked.id))
        .await?
        .expect("answer"))
}

/// What the data tools returned, as the main model saw it in its last generation.
fn tool_results(ai: &FakeAi) -> Vec<Value> {
    let generations = ai.generations();
    let last = generations.last().expect("a generation");

    last.messages
        .iter()
        .filter(|message| message.role == Role::Tool)
        .map(|message| serde_json::from_str(&message.text).expect("tool results are JSON"))
        .collect()
}

#[laravel::test]
async fn a_past_weight_comes_from_the_nearest_weigh_in(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_in_near",
            json!({ "day": "2026-11-04" }),
            "A month ago, on 3 Nov, you weighed 57.2 kg.",
        ),
    );
    let member = member_with_history().await?;
    create!(Memory {
        user_id: member.id,
        text: "PT says weigh in before breakfast",
        source: MemorySource::Thread,
    })
    .await?;

    let answer = ask(&app, &member, "what did I weigh a month ago?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({
            "found": true,
            "asked_day": "2026-11-04",
            "reading": { "day": "2026-11-03", "time": "07:00", "kg": 57.2 },
            "days_away": 1,
        })]
    );
    assert_eq!(answer.text, "A month ago, on 3 Nov, you weighed 57.2 kg.");
    assert!(answer.cards.0.is_empty());

    let first = &ai.generations()[0];
    assert!(first.system.contains("Today is Thursday 2026-12-03"));
    assert!(first.system.contains("- PT says weigh in before breakfast"));
    assert!(first.tools.iter().any(|tool| tool.name == "weigh_ins"));

    Ok(())
}

#[laravel::test]
async fn averages_and_bests_match_the_stored_weigh_ins(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-11-26", "to": "2026-12-03" }),
            "You averaged 58.3 kg this past week.",
        ),
    );
    let member = member_with_history().await?;

    ask(&app, &member, "what's my average weight this week?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 3);
    assert_eq!(result["average_kg"], 58.3);
    assert_eq!(result["lightest"]["kg"], 58.0);
    assert_eq!(
        result["heaviest"],
        json!({ "day": "2026-12-03", "time": "08:00", "kg": 58.5 })
    );
    assert_eq!(result["change_kg"], 0.5);
    assert_eq!(result["readings"].as_array().map(Vec::len), Some(3));

    Ok(())
}

#[laravel::test]
async fn without_matching_weigh_ins_the_tools_say_so(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-10-01", "to": "2026-10-31" }),
            "I don't have any Weigh-ins from October.",
        ),
    );
    let member = member_with_history().await?;

    let answer = ask(&app, &member, "what did I weigh in October?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({ "count": 0, "note": "No Weigh-ins in this range." })]
    );
    assert_eq!(answer.text, "I don't have any Weigh-ins from October.");
    assert!(ai.generations()[0].system.contains("never estimate, guess or invent"));

    Ok(())
}

#[laravel::test]
async fn a_member_with_no_weigh_ins_gets_nothing_to_go_on(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_in_near",
            json!({ "day": "2026-11-03" }),
            "No Weigh-ins logged yet.",
        ),
    );
    let member = onboarded_member().await?;
    WeighIn::query().filter(WeighIn::user_id.eq(member.id)).delete().await?;

    ask(&app, &member, "what did I weigh a month ago?").await?;

    assert_eq!(
        tool_results(&ai),
        [json!({ "found": false, "note": "The Member has no Weigh-ins yet." })]
    );

    Ok(())
}

#[laravel::test]
async fn the_tools_read_only_the_asking_members_weigh_ins(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(&app, answering("weigh_ins", json!({}), "Your heaviest was 58.5 kg."));
    let member = member_with_history().await?;
    let stranger = onboarded_member().await?;
    weighed(&stranger, 91.4, "2026-11-20T00:00:00Z").await?;

    ask(&app, &member, "what's the most I've ever weighed?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 4);
    assert_eq!(result["heaviest"]["kg"], 58.5);
    assert_eq!(result["lightest"]["kg"], 57.2);

    Ok(())
}

#[laravel::test]
async fn questions_never_change_anything(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    fake_ai(
        &app,
        FakeAi::new()
            .decides("question", 0.95)
            .replies(calling("weigh_ins", json!({})))
            .replies(calling("weigh_in_near", json!({ "day": "2026-12-01" })))
            .replies(Generated {
                text: "You weighed 58.3 kg on Tuesday.".into(),
                ..Generated::default()
            }),
    );
    let member = member_with_history().await?;
    let weigh_ins = WeighIn::query().count().await?;

    let answer = ask(&app, &member, "did I weigh 62.3 on tuesday?").await?;

    assert_eq!(WeighIn::query().count().await?, weigh_ins);
    assert_eq!(Activity::query().count().await?, 0);
    assert!(answer.cards.0.is_empty());

    Ok(())
}

#[laravel::test]
async fn unknown_tools_and_bad_arguments_go_back_as_errors(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        FakeAi::new().decides("question", 0.95).replies(Generated {
            tool_calls: vec![
                ToolCall {
                    id: "call_1".into(),
                    name: "best_squat".into(),
                    arguments: json!({}),
                },
                ToolCall {
                    id: "call_2".into(),
                    name: "weigh_in_near".into(),
                    arguments: json!({ "day": "last tuesday" }),
                },
            ],
            ..Generated::default()
        }),
    );
    let member = member_with_history().await?;

    let answer = ask(&app, &member, "what's my best squat?").await?;

    let results = tool_results(&ai);
    assert_eq!(results[0]["error"], "There is no tool called `best_squat`.");
    assert!(
        results[1]["error"]
            .as_str()
            .unwrap()
            .starts_with("Bad arguments for `weigh_in_near`")
    );
    assert_eq!(
        answer.text,
        "I couldn't work that out from your logs. Try asking another way."
    );

    Ok(())
}

#[laravel::test]
async fn the_model_must_answer_after_four_rounds_of_look_ups(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let mut ai = FakeAi::new().decides("question", 0.95);
    for _ in 0..5 {
        ai = ai.replies(calling("weigh_ins", json!({})));
    }
    let ai = fake_ai(&app, ai);
    let member = member_with_history().await?;

    ask(&app, &member, "how am I trending?").await?;

    let generations = ai.generations();
    assert_eq!(generations.len(), 5);
    assert!(generations[..4].iter().all(|generation| !generation.tools.is_empty()));
    assert!(generations[4].tools.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_weigh_in_before_4_am_counts_for_the_day_before(app: Application) -> laravel::Result<()> {
    app.travel_to(NOW.parse::<Timestamp>()?);
    let ai = fake_ai(
        &app,
        answering(
            "weigh_ins",
            json!({ "from": "2026-12-01", "to": "2026-12-01" }),
            "58.3 kg on Tuesday.",
        ),
    );
    let member = member_with_history().await?;
    // 03:00 on Tuesday in Ho Chi Minh City still belongs to Monday...
    weighed(&member, 59.9, "2026-11-30T20:00:00Z").await?;

    ask(&app, &member, "what did I weigh on tuesday?").await?;

    let result = &tool_results(&ai)[0];
    assert_eq!(result["count"], 1);
    assert_eq!(result["first"]["kg"], 58.3);

    Ok(())
}

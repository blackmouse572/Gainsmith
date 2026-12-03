use std::path::PathBuf;
use std::sync::Arc;

use app::ai::{AiClient, FakeAi, FakeCall, JEV, Usage};
use app::evaluation::{Expected, Kind, LABELED_SET, Language, parse_set};
use laravel::testing::prelude::*;

const SONNET: &str = "anthropic/claude-sonnet-4.5";

fn fake_ai(app: &Application, ai: FakeAi) -> Arc<FakeAi> {
    let ai = Arc::new(ai);
    app.swap_as(Arc::clone(&ai) as Arc<dyn AiClient>);
    ai
}

/// A small labeled set: plain notation, a clear meal and a message the agent should ask about.
fn small_set(name: &str) -> PathBuf {
    let file = std::env::temp_dir().join(format!("gainsmith-{name}-{}.json", std::process::id()));
    std::fs::write(
        &file,
        r#"[
            { "kind": "weigh_in", "language": "en", "intent": "weigh_in", "text": "62.4" },
            { "kind": "meal", "language": "en", "intent": "meal", "text": "had 2 eggs and toast" },
            { "kind": "unclear", "language": "en", "intent": "unclear", "text": "the usual" }
        ]"#,
    )
    .unwrap();
    file
}

fn decided_models(ai: &FakeAi) -> Vec<(String, String)> {
    ai.calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Decide { key, model, .. } => Some((key, model)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_labeled_set_covers_every_kind_in_every_language() {
    let labeled = parse_set(LABELED_SET).expect("the labeled set parses");

    assert!(
        (140..=160).contains(&labeled.len()),
        "about 150 messages, got {}",
        labeled.len()
    );
    for kind in Kind::ALL {
        for language in Language::ALL {
            assert!(
                labeled
                    .iter()
                    .any(|message| message.kind == kind && message.language == language),
                "no {kind:?} message in {language:?}"
            );
        }
    }
    for expected in Expected::all() {
        assert!(
            labeled.iter().any(|message| message.intent == Some(expected)),
            "nothing labeled {}",
            expected.name()
        );
    }
    assert!(labeled.iter().any(|message| message.memory));
}

#[laravel::test]
async fn the_jev_path_reports_accuracy_cascades_questions_and_cost(app: Application) -> laravel::Result<()> {
    let ai = fake_ai(
        &app,
        FakeAi::new()
            .spends(Usage::tokens(1_000, 0))
            // "had 2 eggs and toast": a sure meal, and no lasting fact.
            .decides("meal", 0.95)
            .decides("nothing", 0.95)
            // "the usual": Jev is unsure, the main model too, so the agent asks.
            .decides("meal", 0.4)
            .decides("meal", 0.5)
            .decides("nothing", 0.9),
    );
    let set = small_set("jev");

    app.command_args([
        "agent:evaluate",
        "--path",
        "jev",
        "--openrouter-key",
        "sk-or-eval",
        "--set",
        set.to_str().unwrap(),
    ])
    .await
    .assert_successful()
    .assert_output_contains("Jev path (OpenRouter) (3 messages)")
    .assert_output_contains("weigh_in")
    .assert_output_contains("unclear")
    .assert_output_contains("Read without a model: 33.3%")
    .assert_output_contains("Cascade rate: 33.3%")
    .assert_output_contains("Question rate: 33.3%")
    // Jev has no published price; the one Sonnet call is 1,000 tokens at $3 per million, over 3 messages.
    .assert_output_contains("Cost per 1,000 messages (reading only): $1.0000 (some calls unpriced)")
    .assert_output_missing("DeepSeek-only path");

    let jev = || ("sk-or-eval".to_owned(), JEV.to_owned());
    let sonnet = ("sk-or-eval".to_owned(), SONNET.to_owned());
    assert_eq!(
        decided_models(&ai),
        [jev(), jev(), jev(), sonnet, jev()],
        "62.4 needs no model; the unsure reading cascades to the main model"
    );

    Ok(())
}

#[laravel::test]
async fn the_deep_seek_only_path_decides_with_the_main_model_and_never_cascades(
    app: Application,
) -> laravel::Result<()> {
    let ai = fake_ai(&app, FakeAi::new().decides("meal", 0.95).decides("nothing", 0.95));
    let set = small_set("deep-seek");

    app.command_args([
        "agent:evaluate",
        "--path",
        "deep-seek",
        "--deepseek-key",
        "sk-ds-eval",
        "--set",
        set.to_str().unwrap(),
    ])
    .await
    .assert_successful()
    .assert_output_contains("DeepSeek-only path (3 messages)")
    .assert_output_contains("Cascade rate: 0.0%");

    let models = decided_models(&ai);
    assert!(!models.is_empty());
    assert!(
        models
            .iter()
            .all(|(key, model)| key == "sk-ds-eval" && model == "deepseek-flash"),
        "every decision runs on the DeepSeek key and model: {models:?}"
    );

    Ok(())
}

#[laravel::test]
async fn a_path_stops_when_the_provider_refuses_the_key(app: Application) -> laravel::Result<()> {
    fake_ai(&app, FakeAi::new().out_of_credit("sk-or-empty"));
    let set = small_set("refused");

    app.command_args([
        "agent:evaluate",
        "--path",
        "jev",
        "--openrouter-key",
        "sk-or-empty",
        "--set",
        set.to_str().unwrap(),
    ])
    .await
    .assert_exit_code(1)
    .assert_error_output_contains("credit has run out");

    Ok(())
}

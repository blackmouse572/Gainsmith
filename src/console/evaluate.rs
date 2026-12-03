use std::path::PathBuf;

use laravel::console::{Console, clap, command};
use laravel::container::Inject;

use crate::agent::Failure;
use crate::ai::{AiClient, Credentials};
use crate::evaluation::{self, LABELED_SET, Labeled, Outcome, Path, Report, percent};

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
enum Paths {
    Jev,
    DeepSeek,
    Both,
}

/// Run the labeled messages through the agent's reading on real providers and report how it did.
///
/// Spends tokens on the keys given. Keys come from --openrouter-key and --deepseek-key, or from the
/// OPENROUTER_API_KEY and DEEPSEEK_API_KEY environment variables; a path without a key is skipped.
#[command("agent:evaluate")]
#[allow(clippy::too_many_arguments)]
async fn evaluate(
    /// Which connection paths to run.
    #[arg(long, value_enum, default_value_t = Paths::Both)]
    path: Paths,
    /// The OpenRouter key for the Jev path.
    #[arg(long)]
    openrouter_key: Option<String>,
    /// The DeepSeek key for the DeepSeek-only path.
    #[arg(long)]
    deepseek_key: Option<String>,
    /// The main model on the Jev path, instead of the default a new connection gets.
    #[arg(long, value_name = "MODEL")]
    openrouter_main: Option<String>,
    /// The model on the DeepSeek-only path, instead of the default a new connection gets.
    #[arg(long, value_name = "MODEL")]
    deepseek_main: Option<String>,
    /// A labeled set to run instead of evaluation/labeled-set.json.
    #[arg(long, value_name = "FILE")]
    set: Option<PathBuf>,
    /// Run only the first N messages, for a cheap trial.
    #[arg(long, value_name = "N")]
    limit: Option<usize>,
    console: &mut Console,
    ai: Inject<dyn AiClient>,
) -> laravel::Result<u8> {
    let json = match &set {
        Some(file) => std::fs::read_to_string(file)?,
        None => LABELED_SET.to_owned(),
    };
    let mut labeled = match evaluation::parse_set(&json) {
        Ok(labeled) => labeled,
        Err(error) => {
            console.error(format!("The labeled set doesn't read: {error}"));
            return Ok(1);
        }
    };
    labeled.truncate(limit.unwrap_or(labeled.len()));

    let runs = [
        (Path::Jev, key_of(openrouter_key, "OPENROUTER_API_KEY"), openrouter_main),
        (
            Path::DeepSeekOnly,
            key_of(deepseek_key, "DEEPSEEK_API_KEY"),
            deepseek_main,
        ),
    ];
    let mut ran = 0;
    let mut failed = false;
    for (run, key, main_model) in runs {
        let wanted = matches!(
            (path, run),
            (Paths::Both, _) | (Paths::Jev, Path::Jev) | (Paths::DeepSeek, Path::DeepSeekOnly)
        );
        if !wanted {
            continue;
        }
        let Some(key) = key else {
            console.warn(format!("Skipping the {}: no key.", run.name()));
            continue;
        };

        ran += 1;
        match evaluate_path(console, &*ai, run, &key, main_model.as_deref(), &labeled).await {
            Ok(()) => {}
            Err(Failure::Ai(error)) => {
                console.error(format!("The {} stopped: {error}", run.name()));
                failed = true;
            }
            Err(Failure::App(error)) => return Err(error),
        }
    }

    if ran == 0 {
        console.error("No path ran. Give a key with --openrouter-key or --deepseek-key.");
        return Ok(1);
    }

    Ok(u8::from(failed))
}

async fn evaluate_path(
    console: &mut Console,
    ai: &dyn AiClient,
    path: Path,
    key: &str,
    main_model: Option<&str>,
    labeled: &[Labeled],
) -> Result<(), Failure> {
    let catalogue = ai.catalogue(&Credentials::new(path.provider(), key)).await?;
    let Some(readers) = path.readers(key, &catalogue, main_model) else {
        console.error(format!(
            "The {} has no main model: pass one with --openrouter-main or --deepseek-main.",
            path.name()
        ));
        return Ok(());
    };
    console.info(format!(
        "{}: deciding with {}, main model {}, {} messages.",
        path.name(),
        readers.decision_model,
        readers.main_model,
        labeled.len()
    ));

    let mut outcomes: Vec<Outcome> = Vec::with_capacity(labeled.len());
    for message in labeled {
        let outcome = evaluation::read(ai, &readers, message.clone()).await?;
        if outcome.correct() == Some(false) {
            console.verbose(format!(
                "missed: \"{}\" expected {}, read as {}",
                outcome.labeled.text,
                outcome.labeled.intent.map_or("-", |expected| expected.name()),
                outcome.read_as()
            ));
        }
        outcomes.push(outcome);
    }

    print(console, path, &Report::of(&outcomes, &catalogue));
    Ok(())
}

fn print(console: &mut Console, path: Path, report: &Report) {
    console.new_line();
    console.line(format!("{} ({} messages)", path.name(), report.messages));
    let rows: Vec<[String; 4]> = report
        .scores
        .iter()
        .chain([&report.overall, &report.memory])
        .map(|score| {
            [
                score.label.clone(),
                score.messages.to_string(),
                score.correct.to_string(),
                percent(score.accuracy()),
            ]
        })
        .collect();
    console.table(["Intent", "Messages", "Correct", "Accuracy"], rows);
    console.line(format!("False memories: {}", report.false_memories));
    console.line(format!("Read without a model: {}", percent(report.plain_rate)));
    console.line(format!("Cascade rate: {}", percent(report.cascade_rate)));
    console.line(format!("Question rate: {}", percent(report.question_rate)));
    console.line(format!(
        "Cost per 1,000 messages (reading only): ${:.4}{}",
        report.cost_per_thousand,
        if report.partly_priced {
            " (some calls unpriced)"
        } else {
            ""
        }
    ));
}

fn key_of(given: Option<String>, variable: &str) -> Option<String> {
    given
        .or_else(|| std::env::var(variable).ok())
        .filter(|key| !key.trim().is_empty())
}

# Evaluating how the agent reads messages

`agent:evaluate` runs the labeled set in [`evaluation/labeled-set.json`](../evaluation/labeled-set.json) through the same reading the Thread uses (plain matching, the decision model, the cascade to the main model, the Question Card, and the Memory decision) on real providers, and reports for each path:

- accuracy per intent, overall, and for Memories (plus false memories),
- the share read without a model, the cascade rate and the question rate,
- the estimated cost per 1,000 messages.

It runs both connection paths from ADR 0001 and 0002: the **Jev path** (OpenRouter, Jev decides, the main model takes over when Jev is unsure) and the **DeepSeek-only path** (the DeepSeek main model decides too, so nothing cascades).

The test suite never calls a real provider: `tests/evaluation.rs` runs the command on `FakeAi`.

## Running it locally

openrouter.ai and api.deepseek.com are blocked in the cloud environment, so run this on your own machine. It spends a little on your keys: about 2 to 3 decision calls per message, 146 messages per path.

```sh
cp .env.example .env            # once, if you haven't
cargo run -- key:generate       # once
cargo run -- migrate            # once: plain matching reads the database

OPENROUTER_API_KEY=sk-or-... DEEPSEEK_API_KEY=sk-... cargo run -- agent:evaluate
```

`laravel agent:evaluate` works the same if the Laravel CLI is installed. Passing keys as environment variables keeps them out of your shell history; `--openrouter-key` and `--deepseek-key` work too. A path without a key is skipped.

Useful options:

| Option | What it does |
| --- | --- |
| `--path jev`, `--path deep-seek` | Run one path (default: both). |
| `--limit 20` | Run only the first 20 messages, for a cheap trial. |
| `--openrouter-main <model>` | Main model on the Jev path. Default: what a new connection gets (`anthropic/claude-sonnet-4.5` when offered). |
| `--deepseek-main <model>` | Model on the DeepSeek-only path. Default: `deepseek-flash` when offered. |
| `--set <file>` | Run another labeled set in the same format. |
| `-v` | Also list every message the agent misread. |

The command exits with status 1 when a provider stops a path, such as a rejected key or no credit.

## Reading the numbers

- **Accuracy**: a message counts as correct when the agent reads the labeled intent, or asks (Question Card) for one labeled `unclear`. Messages labeled only as Memories (`"intent": null`) count toward the Memory row, not the intent rows.
- **Read without a model**: plain notation like `62.4` or `hôm nay tập gì`. The evaluation has no Member, so no Exercises are known and plain workout notation still goes to the model.
- **Cascade rate**: share of messages whose intent decision went on to the main model. Always 0 on the DeepSeek-only path.
- **Question rate**: share of messages that ended in a Question Card.
- **Cost per 1,000 messages**: the reading only (intent and Memory decisions, cascades included). Replies, Meal and Workout extraction are not generated, because they would log Entries. Prices come from the provider's reported cost, else from its catalogue; "some calls unpriced" means a model had neither (Jev's price is only known when OpenRouter reports the cost).

## The labeled set

Each message has `text`, `language` (`en`, `vi` or `mix`), `kind`, `intent` (an intent key, `unclear`, or `null`) and optional `memory: true`. Kinds cover every intent plus `memory` (lasting facts) and `check_in_answer` (replies to a Check-in, labeled with the intent they carry), each in all three language styles. A test checks that coverage, so add messages freely but keep every kind in every language.

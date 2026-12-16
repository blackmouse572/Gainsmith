<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/gainsmith-lockup-dark.svg">
    <img src="brand/logo/gainsmith-lockup.svg" alt="Gainsmith" width="280">
  </picture>
</p>

<p align="center">
  <strong>An AI gym and nutrition coach you talk to. Bring your own model key.</strong><br>
  Log meals, photos, workouts and Weigh-ins in one chat. Gainsmith keeps the numbers, nudges you on pace and reviews your week.
</p>

<p align="center">
  <img src="docs/screenshots/meal-photo.png" alt="A meal photo logged in the Thread, with the Context panel beside it" width="900">
</p>

## Why Gainsmith

Most trackers are forms. Gainsmith is a **Thread**: one continuous chat where you type the way you'd text a friend ("lunch: cơm tấm sườn + trứng", "bench 80x8x3, squat 60 for 8, 8, 7", "62.3") or send a photo of your plate. The agent turns that into Entries, answers with typed **Cards** you can edit or undo, and remembers what matters about you.

## Highlights

- **Chat-first logging.** Meals, Workouts and Weigh-ins from plain text in English or Vietnamese. Obvious messages ("62.3", "bench 80x8x3") are matched without calling a model at all.
- **Meal photos.** Snap the plate, add "ate about 3/4", and the main model estimates each Food Item. Best guesses are flagged low confidence so you know what to check.
- **Forgiving workout logs.** Sets, reps and weights in loose shorthand, exercise-only logs filled in later, and Exercises with aliases ("bench", "BB bench" and "đẩy ngực" are one Exercise), compared against your PT's Training Plan.
- **Bring your own AI key.** Connect OpenRouter or DeepSeek with your own key and pick your models. Keys are encrypted at rest, usage is recorded per call, and a failed key gets a "Fix your AI key" Card that retries held messages once it works again.
- **Two models, one decision.** A cheap decision model (Jev on OpenRouter) classifies each message with probabilities. Below 75% confidence it cascades to the main model, then to one short question. Destructive or large changes get a second check, and Daily Target or Training Plan changes wait for your Confirm. See [ADR 0002](docs/adr/0002-jev-decides-main-model-generates.md).
- **Suggestions when you're behind.** The afternoon Check-in tells you how far behind pace you are and suggests foods that fit what's left, shaped by your Memories ("no beef") and loggable with one tap.
- **Check-ins.** Built-in Weigh-in reminder (7:00), Lunch nudge (13:30, only if lunch isn't logged), afternoon pace check (15:00, only when behind), evening Check-in and the Weekly Review, plus your own reminders. Quiet hours and at most 3 a Day.
- **Weekly Review.** Weight trend from 7-day averages, average eating against target and strength changes. When you're not On Track (0.25–0.5 kg a week) it proposes a new Daily Target you can Apply or Keep.
- **Progress.** Daily Weigh-ins with a 7-day average and target pace line, weekly calories against target, top set per session and personal records per Exercise.
- **Context and Memories.** One page (and a panel beside the Thread) with everything the agent uses about you: Daily Target, body stats, Memories you stated, Training Plan and meal photos. You can edit any of it.
- **Activity with real undo.** Every change the app made, linked to the message that caused it. Undo restores things exactly as they were.
- **Corrections and backdating.** "That last set was 6 not 7", "yesterday 7h30 cân 61,8": fix Entries in words and log up to 30 Days back. A Day runs 4:00 AM to 4:00 AM, so late-night snacks count toward the right Day.
- **Reply controls.** Replies stream in. Stop a reply, steer it with a follow-up while it runs, retry it, or react with an emoji.
- **Answers with your data.** Ask "how much protein did I average this week?" and the agent looks it up with read-only data tools, with web search when a question needs it.
- **Your data is yours.** Export Meals, Workouts, Weigh-ins and Memories as CSV, plus meal photos, in one zip.

## Demo

| Log a workout in shorthand | Suggestions when behind pace |
| --- | --- |
| <img src="docs/screenshots/workout.png" alt="Workout Card with Bench press and a new Squat Exercise"> | <img src="docs/screenshots/suggestions-dark.png" alt="Afternoon check with three snack Suggestions, one logged (dark mode)"> |

| Weekly Review with a proposed Daily Target | Activity: what changed, and why |
| --- | --- |
| <img src="docs/screenshots/weekly-review.png" alt="Weekly Review Card, not on track, proposing +200 kcal"> | <img src="docs/screenshots/activity.png" alt="Activity list with Undo on each change"> |

**Progress**

<img src="docs/screenshots/progress.png" alt="Progress page with weight chart, weekly calories and strength per Exercise" width="900">

**Connect your own AI**

<img src="docs/screenshots/connect-ai.png" alt="Onboarding steps to connect OpenRouter or DeepSeek and pick models" width="900">

## How it works

```
Member message ──> Thread handler ──> ProcessMessage job (queue)
                                         │
                      plain matching ────┤ fast path, no model
                      decision model ────┤ intent + probabilities (Jev or main model)
                      main model ────────┤ extracts values, reads photos, writes the reply
                                         ▼
                             Reply = text + typed Cards
                       (Meal, Today, Workout, Weigh-in, Suggestion,
                        Confirm, Weekly Review, Fix your AI key…)
```

- Posting a message returns at once; the queued `ProcessMessage` job runs the agent, watches for Stop or steering, and saves the reply.
- Each intent has its own module under `src/agent/` (meal, workout, weigh-in, correction, daily target, training plan, suggestion, check-in, answer, memory).
- All AI calls go through one `AiClient` seam (`src/ai/`). Tests swap in a scripted `FakeAi`, so `cargo test` never calls a real provider.
- An opt-in conversation agent built on Rig handles small talk and questions and can log meals and Weigh-ins from conversation ([ADR 0004](docs/adr/0004-conversation-agent-owns-talk-and-questions.md)).

## Tech stack

| Layer | Choice |
| --- | --- |
| Backend | [Laravel for Rust](https://laravel.com/rust) (`laravel-rust`, on Axum + Tokio), Rust 2024 edition |
| AI | OpenRouter or DeepSeek on the Member's own key; [Rig](https://github.com/0xPlaygrounds/rig) for chat completions and the agent loop |
| Frontend | Inertia v3, React 19, TypeScript, Tailwind v4, Vite Plus |
| UI kit | shadcn on Base UI, ReUI, free affectUI, Gravity UI icons, Simple Icons for brands; theme from the Doop token export, dark mode follows the device |
| Data | SQLite locally, Postgres in production; database queue, sessions and cache |
| Hosting | [Laravel Cloud](docs/deployment.md): Postgres, queue worker on the App cluster, Scheduler, Object Storage for meal photos |
| CI | GitHub Actions: tests on SQLite and on Postgres, `clippy -D warnings`, `fmt`, typecheck, frontend lint and build |

## Local setup

You need **Rust 1.99+** (`rustup update stable`), **Node 22.18+** and Git.

```sh
git clone https://github.com/blackmouse572/Gainsmith.git
cd Gainsmith

cp .env.example .env          # SQLite at storage/app/database.sqlite by default
npm install
cargo run -- key:generate     # writes APP_KEY; it also encrypts stored AI keys
cargo run -- migrate
cargo run -- db:seed          # optional: test@example.com / password
```

Run everything (web server, queue worker and Vite) with:

```sh
npm run dev                   # http://127.0.0.1:8000
```

The queue worker matters: replies are produced by a queued job, so without `queue:work` your messages stay pending. To run the pieces yourself: `npm run build`, then `cargo run` and `cargo run -- queue:work` in two terminals.

### Your AI key

There's nothing to put in `.env` for AI. Each Member connects their own provider during Onboarding (or later in **Settings → AI providers**):

- **OpenRouter**: one key for hundreds of models. Make one at [openrouter.ai/keys](https://openrouter.ai/keys). Jev is the default decision model; pick any main model that reads images.
- **DeepSeek**: the cheapest option, on DeepSeek's own API. Optionally add an OpenRouter key so Jev makes the decisions and web search works.

The key is tested before it's saved and stored encrypted with `APP_KEY`, so don't rotate `APP_KEY` on a database with connected Members.

## Tests and checks

```sh
cargo test                                   # whole suite, uses the fake AI
cargo test --test meals                      # one feature file
TEST_DATABASE_URL=postgres://… cargo test    # same suite on Postgres, as CI does
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npm run types:check
npm run check
npm run build
```

`cargo run -- agent:evaluate` runs a labeled message set against real providers and spends your keys. It is never part of `cargo test`; see [docs/evaluation.md](docs/evaluation.md).

## Project layout

```
src/agent/          intents, cascade and the conversation agent
src/ai/             provider seam: OpenRouter, DeepSeek, FakeAi
src/jobs/           ProcessMessage and other queued work
src/http/handlers/  Thread, Context, Progress, Activity, Settings, Onboarding…
src/models/         models with their factories and policies
src/*.rs            domain logic: day, today, progress, weekly_review, check_ins, export…
resources/js/       Inertia pages, layouts and components
tests/              one integration test file per feature
brand/              Plate Hammer logo and app icons
```

## Docs

- [GLOSSARY.md](GLOSSARY.md): the domain language (Member, Thread, Card, Entry, Day, Context, Daily Target…)
- [docs/deployment.md](docs/deployment.md): running Gainsmith on Laravel Cloud
- [docs/evaluation.md](docs/evaluation.md): measuring the agent against real providers
- [brand](brand): logo files, app icons and how to use them
- Architecture decision records:
  - [0001 Bring your own AI key](docs/adr/0001-bring-your-own-ai-key.md)
  - [0002 Decision model decides, main model generates](docs/adr/0002-jev-decides-main-model-generates.md)
  - [0003 Context page and UI stack](docs/adr/0003-context-page-and-ui-stack.md)
  - [0004 A conversation agent owns talk and questions](docs/adr/0004-conversation-agent-owns-talk-and-questions.md)

Contributing with an AI agent? Start with [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md); the Laravel for Rust skills are in `.agents/skills/`.

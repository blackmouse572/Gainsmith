<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/gainsmith-lockup-dark.svg">
    <img src="brand/logo/gainsmith-lockup.svg" alt="Gainsmith" width="280">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.99%2B-000000?logo=rust&logoColor=white" alt="Rust 1.99+">
  <img src="https://img.shields.io/badge/Laravel_for_Rust-FF2D20?logo=laravel&logoColor=white" alt="Laravel for Rust">
  <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19">
  <img src="https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white" alt="TypeScript">
  <img src="https://img.shields.io/badge/Inertia-v3-9553E9?logo=inertia&logoColor=white" alt="Inertia v3">
  <img src="https://img.shields.io/badge/Tailwind_CSS-v4-06B6D4?logo=tailwindcss&logoColor=white" alt="Tailwind CSS v4">
  <img src="https://img.shields.io/badge/PostgreSQL-4169E1?logo=postgresql&logoColor=white" alt="PostgreSQL">
  <img src="https://img.shields.io/badge/SQLite-003B57?logo=sqlite&logoColor=white" alt="SQLite">
  <img src="https://img.shields.io/badge/OpenRouter-94A3B8?logo=openrouter&logoColor=white" alt="OpenRouter">
  <img src="https://img.shields.io/badge/DeepSeek-4D6BFE" alt="DeepSeek">
  <img src="https://img.shields.io/badge/Laravel_Cloud-FF2D20?logo=laravel&logoColor=white" alt="Laravel Cloud">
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

- **Log by chatting.** Meals, workouts and Weigh-ins from plain text, in English or Vietnamese.
- **Meal photos.** Snap your plate and get calories and protein per food.
- **Your own AI key.** OpenRouter or DeepSeek, with the models you pick.
- **A coach that keeps up.** Daily Check-ins, snack Suggestions when you're behind, and a Weekly Review that can adjust your Daily Target.
- **Progress.** Weight trend, calories against target and personal records.
- **Context.** Everything the coach knows about you, in one place you can edit.
- **Undo anything.** Activity lists every change, and you can fix Entries just by saying so.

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

Each Member connects their own OpenRouter or DeepSeek key during Onboarding, so there's nothing to set in `.env` for AI.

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

Contributing with an AI agent? Start with [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md); the Laravel for Rust skills are in `.agents/skills/`.

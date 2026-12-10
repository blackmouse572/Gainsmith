# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

AGENTS.md above covers UI conventions, layout, commands and the skills to load. The notes below add what it leaves out.

## Extra commands

- Single test file: `cargo test --test meals`; single test: `cargo test --test meals <name>`. Integration tests live in `tests/*.rs`, one per feature, sharing `tests/support/mod.rs` (`onboarded_member()` gives a Member who has finished Onboarding).
- First-time setup: `cp .env.example .env && npm install && cargo run -- key:generate && cargo run -- migrate`.
- Full dev loop (server, queue worker, Vite): `npm run dev`. The queue worker matters: Thread replies are produced by a queued job, so without `queue:work` messages stay pending.
- CI also runs the suite on Postgres (production is Laravel Cloud Postgres), so keep migrations and queries portable between SQLite and Postgres. Clippy runs with `-D warnings`.
- `cargo run -- agent:evaluate` runs the labeled message set against real providers and spends the Member's keys; see `docs/evaluation.md`. It is never part of `cargo test` (`tests/evaluation.rs` uses the fake AI).

## Architecture

**Message pipeline.** A Member message posted to the Thread (`src/http/handlers/thread/`) returns at once; the `ProcessMessage` job (`src/jobs/process_message.rs`) runs the agent and saves the reply. It also watches for a Stop or a steering message while the reply runs, and re-dispatches messages held back by a failed AI key (`awaiting_key`). A `Reply` is text plus typed `Card`s, independent of the Channel that renders them.

**Agent (`src/agent/`)** implements ADR 0002: plain matching first, then the decision model picks an intent with probabilities, cascading to the main model below `CONFIDENT` (0.75), then to one short Question Card. Each intent has its own module (`meal`, `workout`, `weigh_in`, `correction`, `daily_target`, `training_plan`, `suggestion`, `check_in`, `answer`, `memory`). Destructive or large actions are gated by a second decision check, and Daily Target and Training Plan changes also wait for the Member's Confirm.

**AI client (`src/ai/`)** is the provider seam (ADR 0001): handlers and the agent take `Inject<dyn AiClient>`. `ProviderClient` serves OpenRouter and DeepSeek on the Member's own key (`AiConnection`, encrypted); tests swap in `FakeAi` with scripted decisions, so tests never hit a real provider. Without Jev (DeepSeek-only Members) the main model also decides, so both paths need coverage.

**Domain layer.** Top-level modules such as `day.rs` (the 4:00 AM Day boundary), `today.rs`, `progress.rs`, `weekly_review.rs`, `check_ins.rs`, `entries.rs`, `onboarding.rs`, `photos.rs` and `export.rs` hold logic shared by handlers, the agent and jobs. Models, factories and policies live together in `src/models/`.

**Frontend.** Inertia pages in `resources/js/pages/` are returned from the Rust handlers, which supply props; the shell is `resources/js/layouts/app-layout.tsx`.

## Domain language

Use `GLOSSARY.md` terms (Member, Thread, Card, Entry, Day, Context, Daily Target…) in code, UI copy and tests. The glossary lists words to avoid, such as "user" in product text and "Profile" for Context.

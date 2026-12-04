# Gainsmith

AI-assisted gym tracker. Bring your own model key.

Members chat with an AI coach that plans and adjusts their training, logs workouts and meals, and keeps a Context page of everything it knows about them. AI calls go through the Member's own OpenRouter or DeepSeek key.

## Stack

Laravel for Rust (Axum + Tokio) with Inertia, React, TypeScript, Tailwind v4 and Vite Plus. SQLite and local disk in development; Postgres and Object Storage on Laravel Cloud. UI: shadcn on Base UI, ReUI and free affectUI, Gravity UI icons, themed from the Doop token export. See ADR 0003.

## Getting started

Needs Rust 1.99+, Node 22.18+ and Git.

```sh
cp .env.example .env
npm install
cargo run -- key:generate
cargo run -- migrate
npm run build      # or `npm run dev` for the server, queue and Vite together
cargo run          # http://127.0.0.1:8000
```

## Checks

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npm run types:check
npm run check
npm run build
```

Agent instructions are in `AGENTS.md`, with the Laravel for Rust skills in `.agents/skills/` (linked into `.claude/skills/` for Claude Code).

## Status

- Spec and tickets: Plane project "Gym Tracker" (GYM-1 is the spec, D1–D4 design, 01–19 build).
- Designs: Doop canvas "Gym Tracker". Build tickets start only once their frames are marked ready for dev.

## Docs

- [GLOSSARY.md](GLOSSARY.md): the domain language
- [docs/deployment.md](docs/deployment.md): running Gainsmith on Laravel Cloud
- [docs/evaluation.md](docs/evaluation.md): running the labeled message set against real providers (`agent:evaluate`)
- [brand](brand): logo files, app icons and how to use them
- [docs/adr](docs/adr): architecture decision records
  - [0001 Bring your own AI key](docs/adr/0001-bring-your-own-ai-key.md)
  - [0002 Decision model decides, main model generates](docs/adr/0002-jev-decides-main-model-generates.md)
  - [0003 Context page and UI stack](docs/adr/0003-context-page-and-ui-stack.md)

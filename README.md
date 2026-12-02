# Gainsmith

AI-assisted gym tracker. Bring your own model key.

Members chat with an AI coach that plans and adjusts their training, logs workouts and meals, and keeps a Context page of everything it knows about them. AI calls go through the Member's own OpenRouter or DeepSeek key.

## Status

Planning. No app code yet.

- Spec and tickets: Plane project "Gym Tracker" (GYM-1 is the spec, D1–D4 design, 01–19 build).
- Designs: Doop canvas "Gym Tracker". Build tickets start only once their frames are marked ready for dev.

## Docs

- [GLOSSARY.md](GLOSSARY.md): the domain language
- [brand](brand): logo files, app icons and how to use them
- [docs/adr](docs/adr): architecture decision records
  - [0001 Bring your own AI key](docs/adr/0001-bring-your-own-ai-key.md)
  - [0002 Decision model decides, main model generates](docs/adr/0002-jev-decides-main-model-generates.md)
  - [0003 Context page and UI stack](docs/adr/0003-context-page-and-ui-stack.md)

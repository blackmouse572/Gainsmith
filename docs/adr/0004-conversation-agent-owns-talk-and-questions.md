# 4. A conversation agent owns talk and questions

Date: 2026-12-06
Status: Proposed

## Context

Under ADR 0002 every Member message becomes exactly one intent, and one narrow handler answers it. Small talk is answered by a main-model reply with no tools, so it cannot log anything and sometimes wrongly tells the Member it can't log. Questions run their own tool loop. A message that mixes things ("ate phở, does bún bò have more calories?") gets one intent, so half of it is dropped. Members find the coach reactive, not a partner.

The tool loop in `src/agent/answer.rs` is hand-written. Rig's agent runtime (`rig-agent`) offers a multi-turn tool loop, and Rig already carries our chat completions (ADR 0001).

## Decision

1. **A conversation agent, built on `rig-agent`,** answers SmallTalk and Question messages, including an unsure reading whose likeliest intent logs nothing. It runs only for Members who turn on a Preference (`converses`, off by default) while it is evaluated.
2. **Its tools** are the read-only data look-ups, web search (OpenRouter's built-in search, or the research tool for DeepSeek Members with an OpenRouter key), `log_meal` and `log_weigh_in`. The two logging tools reuse the existing recording code, so Entries, Activity and Cards are identical to the existing paths.
3. **No destructive or large tools.** Corrections and undo, Daily Target changes and Training Plan changes stay on the ADR 0002 path, with their second decision check and the Member's Confirm.
4. **Plain matching and the decision model stay the fast path.** Obvious logs ("62.3", "bench 80x8x3") and confident logging intents never reach the conversation agent.
5. **Its system prompt** carries where the Member stands (time, Today, pace, last Weigh-in, today's Planned Day), their Memories and the Thread's recent turns.
6. **It runs through the AiClient seam** (ADR 0001) via a bridge, so `FakeAi` scripts it in tests and usage is recorded per call as before. Stop and steering still cancel it.

## Consequences

- More main-model calls on talk messages, so more cost per Member who turns it on.
- A Member can log from conversation, and a mixed message can log the Meal and answer the question.
- One place for the coach's voice, instead of a reply per narrow handler.
- Two paths to maintain until the Preference is decided.
- `agent:evaluate` measures intents, not tone, so sample conversations are compared by hand against the existing path before the Preference becomes the default.
- If it proves out, it may later take over Suggestion and Workout logging; that would be a new ADR.

## Related

- ADR 0001 (bring your own AI key, OpenRouter or DeepSeek)
- ADR 0002 (a decision model decides, the main model generates)
- ADR 0003 (Context page and UI stack)

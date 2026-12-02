# 2. A decision model decides, the main model generates

Date: 2026-12-02 (reconstructed from the GYM-1 spec; the original file was lost)
Status: Accepted

## Context

Most Member messages are short and repetitive: "62.3", "bench 80x8x3", "lunch: cơm tấm sườn + trứng", "delete the curls". Sending every one of them to a large model is slow and costly, and a large model left to decide alone tends to guess rather than say it is unsure.

Jev is a small decision model that picks among given options and returns a probability for each. That makes the hard part of the agent (what does this message mean, which Exercise or Food Item does it refer to, what should happen) a choice with a measurable confidence, rather than free text.

Some actions are dangerous if misread: deleting or undoing Entries, or changing the Daily Target or Training Plan.

## Decision

For each Member message the agent runs this pipeline:

1. **Plain matching first.** Obvious names and trivial inputs are resolved without a model (a bare number is a Weigh-in).
2. **The decision model classifies.** It picks the intent (Meal, Weigh-in, Workout, correction or undo, question, Check-in reply, small talk), resolves Exercise and Food Item references as a choice among the Member's existing items plus "new", decides whether the message states a Memory, and picks the action.
3. **Cascade on low confidence.** When the best probability is below a threshold, the decision goes to the main model. If it is still unsure, the agent asks the Member one short question.
4. **The main model generates.** It extracts values, reads photos and Training Plans, calls tools and writes the reply as text plus Cards.
5. **Gate destructive or large actions.** Deleting, undoing, and changing the Daily Target or Training Plan get a second decision check against what the Member actually asked. Daily Target and Training Plan changes also wait for the Member's Confirm.

Without Jev (a DeepSeek Member with no extra OpenRouter key), the main model makes the decisions and reports its own confidence; the same thresholds and gates apply.

Thresholds are set from our own evaluation set: a console command runs about 150 labelled Member messages (Vietnamese, English and mixed) against the real models and reports accuracy per intent, the cascade rate and cost per 1,000 messages for both the Jev path and the DeepSeek-only path. It is never part of the test suite.

## Consequences

- Most messages are handled quickly and cheaply, with the main model only used where it adds value.
- Every decision has a confidence, so "ask one question" is a rule, not a model mood.
- Two model calls on the hard path, and two code paths (with and without Jev) to test. Tests fake the AI client with scripted decisions to cover high confidence, cascade, the one-question fallback, gated actions and the DeepSeek-only path.
- Jev's published accuracy is the vendor's claim; we trust thresholds only after the evaluation set confirms them.

## Related

- ADR 0001 (bring your own AI key, OpenRouter or DeepSeek)
- ADR 0003 (Context page and UI stack)
- Plane: GYM-1 (spec)

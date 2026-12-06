# 1. Every AI call runs on the Member's own key, with OpenRouter or DeepSeek

Date: 2026-12-02 (reconstructed from the GYM-1 spec; the original file was lost)
Status: Accepted

## Context

Gainsmith is agent-first: every message the Member sends goes through a model, and meal photos and Training Plans need an image-capable model. Paying for that with one app-wide key would make the operator carry every Member's usage and pick one model for everyone.

Members care about cost and quality differently. Some want the cheapest setup that works; others want the strongest model available. OpenRouter gives access to many models, including Jev (a small, fast decision model) through one key. DeepSeek is cheap and has an image-capable model of its own.

## Decision

1. **Bring your own key.** Every AI call runs on the Member's own API key. There is no app-wide key and no fallback key. If the key fails, the Thread shows a "Fix your AI key" Card linking to Settings.
2. **Two providers in v1: OpenRouter and DeepSeek.** Other providers are out of scope.
3. **Member-chosen models.** The Member picks a **decision model** and a **main model** from the provider's live model catalogue, with search and prices.
   - The main model must support image input and tool use; this is checked when saving, and models without them are hidden from the main-model choice.
   - On OpenRouter, Jev is pre-selected as the decision model and a strong image-capable model as the main model.
   - On DeepSeek, an image-capable DeepSeek model is pre-selected as the main model (name to be confirmed against DeepSeek's docs at build time). The Member may add an optional OpenRouter key used only for Jev.
4. **Key handling.** Keys are stored encrypted, never returned in full (Settings shows the last 4 characters), and can be replaced or deleted. The Member can test the key before continuing Onboarding.
5. **One client interface.** A provider-agnostic AI client module hides both providers behind one interface: decide among options with probabilities, generate with tools and images, and stream. This interface is the seam the tests fake. Behind it, chat completions (generate, stream, and chat-model decisions) run on Rig (`rig-core`) over Laravel's HTTP client; the key check, the model list and Jev's Decisions API stay plain HTTP because Rig doesn't cover them.
6. **Transparency.** Onboarding shows a plain notice that messages and photos go to the chosen provider, with a link to its privacy policy. Settings shows approximate usage (tokens and dollars per day) from AI usage records.
7. **Switching is safe.** Changing provider or models applies from the next message; nothing in the history is re-analysed.

## Consequences

- No AI cost for the operator, and each Member controls quality and cost.
- Onboarding gains an AI Connection step, and the app is unusable until a working key is saved.
- Two providers means two adapters and two catalogue formats to keep working.
- Without Jev, the main model also makes decisions (see ADR 0002), which is slower and more expensive per message.
- `openrouter.ai` and DeepSeek's API host are blocked in the current cloud environment and must be allowed before the evaluation command or any end-to-end check can run.

## Related

- ADR 0002 (Jev decides, the main model generates)
- Plane: GYM-1 (spec)

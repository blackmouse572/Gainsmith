# 3. A Context page replaces the Memory page, on a shadcn + Base UI + ReUI stack

Date: 2026-12-02
Status: Accepted

## Context

The Member needs to see and correct what the app knows about them. The spec (GYM-1) originally had a standalone **Memory** page listing Memories with edit and delete. But the agent also works from the **Training Plan**, body stats, the **Daily Target** and the photos the Member sent, and those were scattered across Onboarding, Settings and the Thread.

The Member asked for a UI built on **shadcn**, **Base UI**, **ReUI** and affectUI's **Client Context** block (https://www.affectui.com/blocks/client-context). Client Context is a workspace pattern: a panel of notes and files about the person you are working with. It maps naturally to "what my coach knows about me".

Constraints:

- shadcn uses Base UI as its default primitive layer (since mid-2026); ReUI ships a Base UI version of each component. All three install through the shadcn CLI and share one theme.
- Client Context is an affectUI **Pro** block. The Member has no Pro licence, so its source cannot be used.
- Design is done first in Doop (canvas "Gym Tracker", `/c/hLoXT4d5pl`); approved frames are what build tickets implement.

## Decision

1. **Context page.** A single **Context** page replaces the Memory page. It gathers the Member's Memories (edit and delete), Training Plan, body stats, Daily Target and the photos they sent. On phones it is a full page in the bottom navigation (Thread, Progress, Context, Settings); on wide screens it is also a side panel beside the Thread. "Context" is added to the glossary; "Profile", "knowledge base" and "about me" are avoided.
2. **UI stack.**
   - **shadcn on Base UI** for primitives: Button, Input, Select, Badge, Tabs, Sheet, Dialog, forms and Charts (Progress page).
   - **ReUI** (`@reui` registry, Base UI variants) for richer pieces: Stepper (Onboarding), File upload (meal photos, Training Plan), Timeline (Activity).
   - **affectUI (free components only)** for AI pieces: message bubbles, Composer, streaming text, agent activity.
3. **Our own implementation of affectUI patterns.** The Context panel, Card arrival and streaming-text motion are our own re-implementations, using affectUI's public demos only as visual reference. No affectUI Pro source is copied, and no `AFFECTUI_TOKEN` is used.
4. **Design and code stay aligned.** Doop tokens use shadcn's theme variable names (`--background`, `--foreground`, `--primary`, `--card`, `--muted`, `--border`, `--radius`, …) in light and dark themes, and Doop components mirror the code components' names and variants. The Doop Tailwind token export is the app's theme. Dark mode ships in v1 and follows the device setting.

## Consequences

- One place to review and correct everything the agent uses, which makes Memories and the Training Plan easier to trust and fix.
- Ticket D4 designs Context (phone page and wide-screen panel); ticket 11 builds Memory together with the Context page.
- Ticket 01 sets up the shadcn config on Base UI and adds the `@reui` and affectUI registries. `ui.shadcn.com`, `reui.io` and `affectui.com` are blocked in the current cloud environment and must be allowed before ticket 01 starts.
- Re-implementing Pro patterns costs more design and build time than installing the block, and we own its maintenance.
- A build ticket starts only after its Doop frames are marked ready for dev by the Member.

## Related

- ADR 0001 (AI providers: OpenRouter or DeepSeek, Member-selected models, own key)
- ADR 0002 (message pipeline: decision model, main model, cascade)
- Plane: GYM-1 (spec), D1–D4 (design), 01–19 (build)

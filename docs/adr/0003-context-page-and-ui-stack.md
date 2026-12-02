# 3. A Context page replaces the Memory page, on a shadcn + Base UI + ReUI stack

Date: 2026-12-02
Status: Accepted (amended 2026-12-02: desktop app shell and Gravity UI icons)

## Context

The Member needs to see and correct what the app knows about them. The spec (GYM-1) originally had a standalone **Memory** page listing Memories with edit and delete. But the agent also works from the **Training Plan**, body stats, the **Daily Target** and the photos the Member sent, and those were scattered across Onboarding, Settings and the Thread.

The Member asked for a UI built on **shadcn**, **Base UI**, **ReUI** and affectUI's **Client Context** block (https://www.affectui.com/blocks/client-context). Client Context is a workspace pattern: a panel of notes and files about the person you are working with. It maps naturally to "what my coach knows about me".

Constraints:

- shadcn uses Base UI as its default primitive layer (since mid-2026); ReUI ships a Base UI version of each component. All three install through the shadcn CLI and share one theme.
- Client Context is an affectUI **Pro** block. The Member has no Pro licence, so its source cannot be used.
- Design is done first in Doop (canvas "Gym Tracker", `/c/hLoXT4d5pl`); approved frames are what build tickets implement.

## Decision

1. **Context page in a desktop app shell.** A single **Context** page replaces the Memory page. It gathers the Member's Memories (edit and delete), Training Plan, body stats, Daily Target and the photos they sent. The app uses an inset app shell, designed desktop-first: an **AppSidebar** on the left (Thread, Progress, Context, Activity, Settings, plus today's kcal and protein and the Member's plan), the **Thread** as the main panel, and Context as a **WorkPanel** on the right beside the Thread. Choosing Context in the sidebar opens it as a full page. On narrow screens the sidebar collapses into a Sheet and the WorkPanel opens as a full page; there is no bottom navigation. "Context" is added to the glossary; "Profile", "knowledge base" and "about me" are avoided.
2. **UI stack.**
   - **shadcn on Base UI** for primitives: Button, Input, Select, Badge, Tabs, Sheet, Dialog, forms and Charts (Progress page).
   - **ReUI** (`@reui` registry, Base UI variants) for richer pieces: Stepper (Onboarding), File upload (meal photos, Training Plan), Timeline (Activity).
   - **affectUI (free components only)** for AI pieces: message bubbles, Composer, streaming text, agent activity.
   - **Gravity UI icons** (`@gravity-ui/icons`) everywhere, instead of lucide. Gravity has no dumbbell or fork-and-knife, so WeightHanging and Cup stand in.
3. **Our own implementation of affectUI patterns.** The app shell, Chat Composer, Context panel, Card arrival and streaming-text motion are our own re-implementations, using affectUI's public demos only as visual reference. No affectUI Pro source is copied, and no `AFFECTUI_TOKEN` is used.
4. **Design and code stay aligned.** Doop tokens use shadcn's theme variable names (`--background`, `--foreground`, `--primary`, `--card`, `--muted`, `--border`, `--radius`, …) in light and dark themes, and Doop components mirror the code components' names and variants. The Doop Tailwind token export is the app's theme. Dark mode ships in v1 and follows the device setting.

## Consequences

- One place to review and correct everything the agent uses, which makes Memories and the Training Plan easier to trust and fix.
- Ticket D4 designs Context as the WorkPanel and full page inside the app shell (Doop frames `rbey1Ry1C8` light and `KUf67nlNGL` dark), plus the narrow-screen fallback; ticket 11 builds Memory together with the Context page.
- Ticket 01 also installs `@gravity-ui/icons` instead of lucide (shadcn's default icon set).
- Ticket 01 sets up the shadcn config on Base UI and adds the `@reui` and affectUI registries. `ui.shadcn.com`, `reui.io` and `affectui.com` are blocked in the current cloud environment and must be allowed before ticket 01 starts.
- Re-implementing Pro patterns costs more design and build time than installing the block, and we own its maintenance.
- A build ticket starts only after its Doop frames are marked ready for dev by the Member.

## Related

- ADR 0001 (AI providers: OpenRouter or DeepSeek, Member-selected models, own key)
- ADR 0002 (message pipeline: decision model, main model, cascade)
- Plane: GYM-1 (spec), D1–D4 (design), 01–19 (build)

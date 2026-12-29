# Glossary

The domain language for Gainsmith. Use these words in code, UI, tickets and docs. Reconstructed on 2026-12-02 from the GYM-1 spec and ADRs 0001–0003.

## People and connection

- **Member**: a registered user of the app. Not "user", "client" or "athlete" in product text.
- **PT**: the Member's personal trainer. Has no account in v1; their numbers and plans override the app's.
- **Onboarding**: the stepwise setup after registering (body stats, food preferences, Training Plan, AI Connection, Daily Target). The Thread stays locked until the required steps are done.
- **AI Connection**: the Member's provider (OpenRouter or DeepSeek), encrypted key(s), decision model and main model. See ADR 0001.
- **Decision model**: the model that classifies a message and picks the action, returning probabilities. Jev by default on OpenRouter.
- **Jev**: the small, fast decision model available through OpenRouter.
- **Main model**: the image-capable, tool-using model that extracts values, reads photos and Training Plans, and writes replies.
- **Cascade**: handing a low-confidence decision from the decision model to the main model, and then to one short question to the Member. See ADR 0002.

## Conversation

- **Thread**: the single continuous chat between the Member and the agent. The home page.
- **Channel**: a place the Thread is shown. The web chat is the first. An iPhone Shortcut can also send to the Thread with the Member's **Shortcut key** and gets the reply back as plain text. Telegram and Zalo come later.
- **Card**: a typed, interactive reply element (Meal, Today, Weigh-in, Workout, Plan, Suggestion, Confirm, Weekly Review, Fix your AI key, Remembered). Each Channel renders Cards its own way.
- **Confirm**: the Member's explicit approval, required before changing the Daily Target or Training Plan or adding a repeating Check-in.

## Logging

- **Entry**: any logged record: a Meal, a Weigh-in or a Workout.
- **Meal**: something the Member ate, made of Food Items. Logged from text or a photo.
- **Food Item**: one food in a Meal, with amount, calories and protein, and a low-confidence flag for best guesses.
- **Weigh-in**: one body-weight reading in kg.
- **Workout**: a set of exercise sets logged together, with an optional note and optional Planned Day.
- **Exercise**: a named movement, per Member, with aliases ("bench", "BB bench", "đẩy ngực" are one Exercise). Created automatically when first logged.
- **Day**: the period an Entry counts toward, from 4:00 AM to 4:00 AM in the Member's time zone. Entries can be backdated up to 7 Days.
- **Activity**: the list of every change the app made, each linked to the message that caused it and undoable.

## Plan and targets

- **Daily Target**: calories and protein per Day. Source is calculated, adjusted by the Member, or given by the PT. Never recalculated silently.
- **Training Plan**: the PT's program, made of Planned Days. Saved only after the Member confirms how it was read.
- **Planned Day**: one day of the Training Plan with planned exercises (target sets × reps, optional weight).
- **Today Card**: the Card showing calories and protein eaten against the Daily Target for the current Day.
- **Suggestion**: what to eat next when the Member is behind pace, shaped by Memories and budget, loggable with one tap.
- **On Track**: weight gain of 0.25–0.5 kg per week, comparing 7-day averages week over week.
- **Weekly Review**: the Sunday 20:00 Card with weight trend, average eating against target and strength changes, and a target proposal when the Member is not On Track (only after 2 weeks of Weigh-ins).

## Knowing the Member

- **Memory**: a lasting fact the Member stated (dislike, allergy, injury, schedule, budget, PT instruction). Never a guess the Member didn't state.
- **Context**: the page (and the WorkPanel beside the Thread in the app shell) that gathers everything the agent uses about the Member: Memories, Training Plan, body stats, Daily Target and photos. Replaces the old Memory page. See ADR 0003. Avoid "Profile", "knowledge base" and "about me".
- **Check-in**: a scheduled question the agent posts into the Thread (once or repeating), such as the 7:00 Weigh-in. Quiet hours 22:00–7:00, at most 3 per Day; a missed one is superseded by the next of the same kind.

## Pages

- **Progress**: weight chart (daily Weigh-ins, 7-day average, target line), weekly eating against target, strength per Exercise with personal records, and past Weekly Reviews.
- **Settings**: AI Connection, Daily Target, Check-ins, iPhone Shortcut, usage and account deletion.

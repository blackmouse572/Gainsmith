import { router, usePage } from '@inertiajs/react';
import { useEcho } from '@laravel/echo-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { EmptyState } from '@/components/app/empty-state';
import { FixKeyCard } from '@/components/cards/fix-key-card';
import { ConfirmCard } from '@/components/cards/confirm-card';
import { PlanCard } from '@/components/cards/plan-card';
import { PlannedDayCard } from '@/components/cards/planned-day-card';
import { SuggestionCard } from '@/components/cards/suggestion-card';
import { MealCard } from '@/components/cards/meal-card';
import { TodayCard } from '@/components/cards/today-card';
import { WeeklyReviewCard } from '@/components/cards/weekly-review-card';
import { WeighInCard } from '@/components/cards/weigh-in-card';
import { WorkoutCard } from '@/components/cards/workout-card';
import { Button } from '@/components/ui/button';
import {
    MessageScroller,
    MessageScrollerButton,
    MessageScrollerContent,
    MessageScrollerItem,
    MessageScrollerProvider,
    MessageScrollerViewport,
} from '@/components/ui/message-scroller';
import { ContextPanel } from '@/components/context/context-panel';
import type { Context } from '@/components/context/types';
import { CheckInMessage } from '@/components/thread/check-in-message';
import { Composer } from '@/components/thread/composer';
import { MessageBubble } from '@/components/thread/message-bubble';
import { PhotoMessage } from '@/components/thread/photo-message';
import { QuestionPrompt } from '@/components/thread/question-prompt';
import { RememberedNote } from '@/components/thread/remembered-note';
import { ReplyActions, StoppedNote } from '@/components/thread/reply-actions';
import { StreamingText } from '@/components/thread/streaming-text';
import type { CardData, ComposerInfo, Intent, ThreadMessage } from '@/components/thread/types';
import { AppLayout } from '@/layouts/app-layout';
import { liveUpdates } from '@/lib/echo';
import { shrinkPhoto } from '@/lib/shrink-photo';

const today = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'short' });

type Props = { messages: ThreadMessage[]; composer: ComposerInfo; context: Context };
type Answer = { intent?: Intent; about_id?: number; logged_at?: string };
type Upload = { image: string; caption: string; progress: number };

export default function Thread({ messages, composer, context }: Props) {
    const clock = new Intl.DateTimeFormat('en-GB', {
        hour: '2-digit',
        minute: '2-digit',
        timeZone: composer.time_zone,
    });
    const suggestsMeals = usePage<{ member: { suggests_meals: boolean } }>().props.member.suggests_meals;
    const [sending, setSending] = useState(false);
    const [error, setError] = useState<string>();
    const [upload, setUpload] = useState<Upload>();
    const [streamed, setStreamed] = useState<Record<number, string>>({});
    const [shownAtLoad] = useState(() => new Set(messages.map((message) => message.id)));
    // The opened Thread jumps straight to the bottom; once Cards have settled, later scrolls glide.
    const [settled, setSettled] = useState(false);
    useEffect(() => {
        const timer = setTimeout(() => setSettled(true), 1000);
        return () => clearTimeout(timer);
    }, []);
    // How far each streamed reply's reveal got, by the message it answers, so the saved reply carries on from there.
    const revealed = useRef(new Map<number, number>());
    const noteRevealed = useCallback((messageId: number, length: number) => {
        revealed.current.set(messageId, length);
    }, []);

    const working = messages.some((message) => message.author === 'member' && message.status === 'pending');
    const running = messages.findLast(
        (message) => message.author === 'member' && message.status === 'pending' && message.steers_id === null,
    );
    const turnEnds = endsOfTurns(messages);
    const reload = useCallback(() => router.reload({ only: ['messages', 'today', 'context'] }), []);
    const updated = useCallback(
        ({ message_id }: { message_id: number }) => {
            // A steered reply starts over, so the text written so far goes...
            setStreamed((streams) => {
                const rest = { ...streams };
                delete rest[message_id];
                return rest;
            });
            reload();
        },
        [reload],
    );
    const append = useCallback(
        ({ message_id, text }: { message_id: number; text: string }) =>
            setStreamed((streams) => ({ ...streams, [message_id]: (streams[message_id] ?? '') + text })),
        [],
    );

    // Broadcasts carry the reply as it is written; polling is the safety net when they can't reach the page...
    useEffect(() => {
        if (!working) return;
        const timer = setInterval(reload, liveUpdates ? 5000 : 1200);
        return () => clearInterval(timer);
    }, [working, reload]);

    const stop = () =>
        running && router.post(`/messages/${running.id}/stop`, {}, { preserveScroll: true, only: ['messages'] });

    const retry = (messageId: number) =>
        router.post(
            `/messages/${messageId}/retry`,
            {},
            {
                preserveScroll: true,
                only: ['messages', 'today', 'context'],
                onStart: () => {
                    setSending(true);
                    setError(undefined);
                },
                onError: (errors) => setError(errors.retry),
                onFinish: () => setSending(false),
            },
        );

    const react = (messageId: number, emoji: string | null) =>
        router.put(
            `/messages/${messageId}/reaction`,
            { emoji: emoji ?? '' },
            {
                preserveScroll: true,
                only: ['messages'],
                onError: (errors) => setError(errors.emoji),
            },
        );

    const send = (text: string, answer?: Answer) =>
        router.post(
            '/thread/messages',
            { text, ...answer },
            {
                preserveScroll: true,
                only: ['messages', 'today', 'context'],
                onStart: () => {
                    setSending(true);
                    setError(undefined);
                },
                onError: (errors) => setError(errors.text ?? errors.logged_at),
                onFinish: () => setSending(false),
            },
        );

    // A photo shows in the Thread at once with its upload progress, then as the Member's message the app reads...
    const sendPhoto = async (text: string, original: File, loggedAt?: string) => {
        setSending(true);
        setError(undefined);
        const photo = await shrinkPhoto(original);
        const image = URL.createObjectURL(photo);
        setUpload({ image, caption: text, progress: 0 });

        router.post(
            '/thread/messages',
            { text, photo, logged_at: loggedAt },
            {
                forceFormData: true,
                preserveScroll: true,
                only: ['messages', 'today', 'context'],
                onProgress: (event) =>
                    setUpload((upload) => upload && { ...upload, progress: event?.percentage ?? upload.progress }),
                onError: (errors) => setError(errors.photo ?? errors.text ?? errors.logged_at),
                onFinish: () => {
                    setSending(false);
                    setUpload(undefined);
                    URL.revokeObjectURL(image);
                },
            },
        );
    };

    const last = messages.at(-1);

    return (
        <AppLayout
            title="Thread"
            subtitle={today.format(new Date())}
            workPanel={{
                title: 'Context',
                content: <ContextPanel context={context} />,
            }}
        >
            {liveUpdates && <LiveThread channel={composer.channel} onDelta={append} onUpdated={updated} />}

            <div className="flex h-full flex-col">
                {messages.length === 0 && !upload ? (
                    <div className="flex min-h-0 flex-1 items-center justify-center">
                        <EmptyState title="What did you eat, lift or weigh?">
                            Tell me in your own words, in English or Vietnamese. I'll log it and keep you on pace for
                            your Daily Target.
                        </EmptyState>
                    </div>
                ) : (
                    // Each Member message sent on this page anchors its turn: it rises to the top with a peek of the
                    // turn before, and the reply writes itself out below it. Messages already there at load are not
                    // anchors: the page keeps only the latest messages, so a new one drops the oldest and the
                    // scroller would take an old, never-shown anchor for the new turn and jump to the top. autoScroll
                    // holds the opened Thread at the bottom while Cards and photos settle their heights.
                    <MessageScrollerProvider autoScroll scrollPreviousItemPeek={64} scrollMargin={16}>
                        <MessageScroller className="flex-1">
                            <MessageScrollerViewport
                                aria-label="Thread"
                                className={settled ? 'scroll-smooth' : undefined}
                            >
                                <MessageScrollerContent className="mx-auto w-full max-w-3xl gap-4 px-4 py-6">
                                    {messages.map((message) => (
                                        <MessageScrollerItem
                                            key={message.id}
                                            messageId={String(message.id)}
                                            scrollAnchor={message.author === 'member' && !shownAtLoad.has(message.id)}
                                            className="flex flex-col gap-4"
                                        >
                                            {message.author === 'member' && (message.photo_path || !message.text) ? (
                                                <PhotoMessage
                                                    state={message.status === 'pending' ? 'analysing' : 'sent'}
                                                    image={message.photo_path && `/messages/${message.id}/photo`}
                                                    caption={message.text}
                                                    time={clock.format(new Date(message.created_at))}
                                                    reaction={message.reaction}
                                                />
                                            ) : message.author === 'member' ? (
                                                <MessageBubble
                                                    from="member"
                                                    text={message.text}
                                                    time={clock.format(new Date(message.created_at))}
                                                    loggedFor={
                                                        message.logged_at
                                                            ? `${dayAndTime(message.logged_at, composer.time_zone)}`
                                                            : undefined
                                                    }
                                                    reaction={message.reaction}
                                                />
                                            ) : message.cards[0]?.type === 'check_in' ? (
                                                <CheckInMessage
                                                    kicker={message.cards[0].kicker}
                                                    text={message.text}
                                                    actions={
                                                        message.cards[0].kind === 'pace' &&
                                                        suggestsMeals &&
                                                        message === last && (
                                                            <Button
                                                                variant="outline"
                                                                size="sm"
                                                                disabled={sending}
                                                                onClick={() =>
                                                                    send('Suggest a snack', { intent: 'suggestion' })
                                                                }
                                                            >
                                                                Suggest a snack
                                                            </Button>
                                                        )
                                                    }
                                                />
                                            ) : (
                                                <div className="group/reply flex flex-col gap-4">
                                                    {message.text && (
                                                        <MessageBubble
                                                            from="app"
                                                            text={message.text}
                                                            failed={message.status === 'failed'}
                                                            revealFrom={
                                                                message.reply_to_id === null ||
                                                                shownAtLoad.has(message.id)
                                                                    ? undefined
                                                                    : revealed.current.get(message.reply_to_id)
                                                            }
                                                        />
                                                    )}
                                                    {message.cards.map((card, index) => (
                                                        <ThreadCard
                                                            key={index}
                                                            card={card}
                                                            messageId={message.id}
                                                            fresh={!shownAtLoad.has(message.id)}
                                                            answerable={message === last && !sending}
                                                            onAnswer={send}
                                                            onReply={(text) => send(text)}
                                                        />
                                                    ))}
                                                    <ReplyActions
                                                        reaction={message.reaction}
                                                        reactions={composer.reactions}
                                                        onReact={(emoji) => react(message.id, emoji)}
                                                        onRetry={
                                                            isRetryable(message)
                                                                ? () => retry(message.reply_to_id as number)
                                                                : undefined
                                                        }
                                                        failed={message.status === 'failed'}
                                                        busy={sending || working}
                                                    />
                                                </div>
                                            )}
                                            {turnEnds.get(message.id)?.status === 'pending' && (
                                                <StreamingText
                                                    status="Working on it…"
                                                    text={streamed[turnEnds.get(message.id)!.id] ?? ''}
                                                    onShown={(length) =>
                                                        noteRevealed(turnEnds.get(message.id)!.id, length)
                                                    }
                                                />
                                            )}
                                            {turnEnds.get(message.id)?.status === 'stopped' && (
                                                <StoppedNote
                                                    onRetry={() => retry(turnEnds.get(message.id)!.id)}
                                                    busy={sending || working}
                                                />
                                            )}
                                        </MessageScrollerItem>
                                    ))}
                                    {upload && (
                                        <MessageScrollerItem messageId="upload" scrollAnchor>
                                            <PhotoMessage
                                                state="uploading"
                                                image={upload.image}
                                                progress={upload.progress}
                                                caption={upload.caption}
                                            />
                                        </MessageScrollerItem>
                                    )}
                                </MessageScrollerContent>
                            </MessageScrollerViewport>
                            <MessageScrollerButton variant="outline" className="rounded-full shadow-sm" />
                        </MessageScroller>
                    </MessageScrollerProvider>
                )}

                <div className="mx-auto w-full max-w-3xl px-4 pb-4">
                    <Composer
                        model={composer.model}
                        timeZone={composer.time_zone}
                        earliest={composer.earliest}
                        sending={sending}
                        working={running !== undefined}
                        error={error}
                        onSend={(text, photo, loggedAt) =>
                            photo ? sendPhoto(text, photo, loggedAt) : send(text, { logged_at: loggedAt })
                        }
                        onStop={stop}
                    />
                </div>
            </div>
        </AppLayout>
    );
}

/** "Thu 4 Dec, 07:30" in the Member's time zone. */
function dayAndTime(at: string, timeZone: string) {
    return new Intl.DateTimeFormat('en-GB', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        hour: '2-digit',
        minute: '2-digit',
        timeZone,
    }).format(new Date(at));
}

/**
 * Each Member message with the messages that steered it is one turn. Maps the last message of every turn to the
 * message that started it, which is where its working line or its stopped note goes.
 */
function endsOfTurns(messages: ThreadMessage[]) {
    const last = new Map<number, number>();
    for (const message of messages) {
        if (message.author !== 'member') continue;
        last.set(message.steers_id ?? message.id, message.id);
    }

    const ends = new Map<number, ThreadMessage>();
    for (const message of messages) {
        const end = last.get(message.id);
        if (message.author === 'member' && message.steers_id === null && end !== undefined) ends.set(end, message);
    }

    return ends;
}

/** A failed reply, or one that only talked, can run again. One that logged something is undone in Activity first. */
function isRetryable(reply: ThreadMessage) {
    return reply.reply_to_id !== null && (reply.status === 'failed' || reply.cards.length === 0);
}

function ThreadCard({
    card,
    messageId,
    fresh,
    answerable,
    onAnswer,
    onReply,
}: {
    card: CardData;
    messageId: number;
    fresh: boolean;
    answerable: boolean;
    onAnswer: (text: string, answer: Answer) => void;
    onReply: (text: string) => void;
}) {
    switch (card.type) {
        case 'weigh_in':
            return <WeighInCard card={card} fresh={fresh} />;
        case 'plan':
            return <PlanCard card={card} />;
        case 'planned_day':
            return <PlannedDayCard card={card} />;
        case 'workout':
            return <WorkoutCard card={card} />;
        case 'meal':
            return <MealCard card={card} fresh={fresh} />;
        case 'today':
            return <TodayCard card={card} fresh={fresh} />;
        case 'question':
            return (
                <QuestionPrompt
                    question={card.question}
                    hint={card.hint}
                    options={card.options.map((option) => option.label)}
                    answerable={answerable}
                    onAnswer={(index) => {
                        const option = card.options[index];
                        onAnswer(option.label, { intent: option.intent, about_id: card.about_id });
                    }}
                />
            );
        case 'follow_up':
            return (
                <QuestionPrompt
                    question={card.question}
                    hint="Or just type it. I've logged my best guess either way."
                    options={card.options}
                    answerable={answerable && !card.closed}
                    onAnswer={(index) => onReply(card.options[index])}
                />
            );
        case 'fix_ai_key':
            return <FixKeyCard card={card} />;
        case 'confirm':
            return <ConfirmCard card={card} />;
        case 'weekly_review':
            return <WeeklyReviewCard card={card} />;
        case 'suggestion':
            return <SuggestionCard card={card} messageId={messageId} />;
        case 'check_in':
            return null;
        case 'remembered':
            return <RememberedNote>{card.text}</RememberedNote>;
    }
}

function LiveThread({
    channel,
    onDelta,
    onUpdated,
}: {
    channel: string;
    onDelta: (event: { message_id: number; text: string }) => void;
    onUpdated: (event: { message_id: number }) => void;
}) {
    useEcho<{ message_id: number; text: string }>(channel, '.reply.delta', onDelta);
    useEcho<{ message_id: number }>(channel, '.thread.updated', onUpdated);

    return null;
}

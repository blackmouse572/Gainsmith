import { router, usePage } from '@inertiajs/react';
import { useEcho } from '@laravel/echo-react';
import { Fragment, useCallback, useEffect, useRef, useState } from 'react';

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
import { ContextPanel } from '@/components/context/context-panel';
import type { Context } from '@/components/context/types';
import { CheckInMessage } from '@/components/thread/check-in-message';
import { Composer } from '@/components/thread/composer';
import { MessageBubble } from '@/components/thread/message-bubble';
import { PhotoMessage } from '@/components/thread/photo-message';
import { QuestionPrompt } from '@/components/thread/question-prompt';
import { RememberedNote } from '@/components/thread/remembered-note';
import { StreamingText } from '@/components/thread/streaming-text';
import type { CardData, ComposerInfo, Intent, ThreadMessage } from '@/components/thread/types';
import { AppLayout } from '@/layouts/app-layout';
import { liveUpdates } from '@/lib/echo';
import { shrinkPhoto } from '@/lib/shrink-photo';

const today = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'short' });

type Props = { messages: ThreadMessage[]; composer: ComposerInfo; context: Context };
type Answer = { intent: Intent; about_id?: number };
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
    const end = useRef<HTMLDivElement>(null);
    const [shownAtLoad] = useState(() => new Set(messages.map((message) => message.id)));

    const working = messages.some((message) => message.author === 'member' && message.status === 'pending');
    const reload = useCallback(() => router.reload({ only: ['messages', 'today', 'context'] }), []);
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

    useEffect(() => {
        end.current?.scrollIntoView({ block: 'end' });
    }, [messages.length, streamed, upload]);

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
                onError: (errors) => setError(errors.text),
                onFinish: () => setSending(false),
            },
        );

    // A photo shows in the Thread at once with its upload progress, then as the Member's message the app reads...
    const sendPhoto = async (text: string, original: File) => {
        setSending(true);
        setError(undefined);
        const photo = await shrinkPhoto(original);
        const image = URL.createObjectURL(photo);
        setUpload({ image, caption: text, progress: 0 });

        router.post(
            '/thread/messages',
            { text, photo },
            {
                forceFormData: true,
                preserveScroll: true,
                only: ['messages', 'today', 'context'],
                onProgress: (event) =>
                    setUpload((upload) => upload && { ...upload, progress: event?.percentage ?? upload.progress }),
                onError: (errors) => setError(errors.photo ?? errors.text),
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
            {liveUpdates && <LiveThread channel={composer.channel} onDelta={append} onUpdated={reload} />}

            <div className="flex h-full flex-col">
                <div className="min-h-0 flex-1 overflow-y-auto">
                    {messages.length === 0 && !upload ? (
                        <div className="flex min-h-full items-center justify-center">
                            <EmptyState title="What did you eat, lift or weigh?">
                                Tell me in your own words, in English or Vietnamese. I'll log it and keep you on pace
                                for your Daily Target.
                            </EmptyState>
                        </div>
                    ) : (
                        <div className="mx-auto flex max-w-3xl flex-col gap-4 px-4 py-6">
                            {messages.map((message) => (
                                <Fragment key={message.id}>
                                    {message.author === 'member' && (message.photo_path || !message.text) ? (
                                        <PhotoMessage
                                            state={message.status === 'pending' ? 'analysing' : 'sent'}
                                            image={message.photo_path && `/messages/${message.id}/photo`}
                                            caption={message.text}
                                            time={clock.format(new Date(message.created_at))}
                                        />
                                    ) : message.author === 'member' ? (
                                        <MessageBubble
                                            from="member"
                                            text={message.text}
                                            time={clock.format(new Date(message.created_at))}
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
                                        <>
                                            {message.text && (
                                                <MessageBubble
                                                    from="app"
                                                    text={message.text}
                                                    failed={message.status === 'failed'}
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
                                        </>
                                    )}
                                    {message.author === 'member' && message.status === 'pending' && (
                                        <StreamingText status="Working on it…" text={streamed[message.id] ?? ''} />
                                    )}
                                </Fragment>
                            ))}
                            {upload && (
                                <PhotoMessage
                                    state="uploading"
                                    image={upload.image}
                                    progress={upload.progress}
                                    caption={upload.caption}
                                />
                            )}
                            <div ref={end} />
                        </div>
                    )}
                </div>

                <div className="mx-auto w-full max-w-3xl px-4 pb-4">
                    <Composer
                        model={composer.model}
                        sending={sending}
                        error={error}
                        onSend={(text, photo) => (photo ? sendPhoto(text, photo) : send(text))}
                    />
                </div>
            </div>
        </AppLayout>
    );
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
    onUpdated: () => void;
}) {
    useEcho<{ message_id: number; text: string }>(channel, '.reply.delta', onDelta);
    useEcho(channel, '.thread.updated', onUpdated);

    return null;
}

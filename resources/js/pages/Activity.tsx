import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { EmptyState } from '@/components/app/empty-state';
import { TimelineItem } from '@/components/reui/timeline';
import { MessageBubble } from '@/components/thread/message-bubble';
import { Button } from '@/components/ui/button';
import { ToggleChip } from '@/components/ui/toggle';
import { AppLayout } from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

type Subject = 'meal' | 'workout' | 'weigh_in' | 'memory' | 'daily_target';

type ActivityItem = {
    id: number;
    subject: Subject;
    action: 'added' | 'changed' | 'removed';
    summary: string;
    day: string;
    time: string;
    undone_time: string | null;
    source: { message_id: number; text: string; time: string; reply: string | null } | null;
};

const FILTERS: { subject: Subject | null; label: string }[] = [
    { subject: null, label: 'All' },
    { subject: 'meal', label: 'Meals' },
    { subject: 'workout', label: 'Workouts' },
    { subject: 'weigh_in', label: 'Weigh-ins' },
    { subject: 'memory', label: 'Memories' },
    { subject: 'daily_target', label: 'Daily Target' },
];

/** Every change the app made, newest first, grouped by Day, each linked to its message and undoable. */
export default function Activity({ activities, today }: { activities: ActivityItem[]; today: string }) {
    const [filter, setFilter] = useState<Subject | null>(null);
    const [selectedId, setSelectedId] = useState(() => activities.find((item) => item.source)?.id ?? null);

    if (activities.length === 0) {
        return (
            <AppLayout title="Activity" subtitle="Every change the app made">
                <NoActivity />
            </AppLayout>
        );
    }

    const shown = activities.filter((item) => filter === null || item.subject === filter);
    const days = groupByDay(shown);
    const selected = activities.find((item) => item.id === selectedId && item.source);

    return (
        <AppLayout
            title="Activity"
            subtitle="Every change the app made"
            workPanel={
                selected?.source
                    ? { title: `Message · ${selected.source.time}`, content: <SourcePanel item={selected} /> }
                    : undefined
            }
        >
            <div className="w-full max-w-[680px] px-4 py-6 lg:px-8 lg:py-7">
                <div className="flex flex-col gap-1.5">
                    <h2 className="font-display text-2xl leading-tight font-semibold tracking-tight">
                        What changed, and why
                    </h2>
                    <p className="text-sm text-muted-foreground">
                        Each change links back to the message that caused it. Undo puts things back exactly as they
                        were.
                    </p>
                </div>

                <div className="mt-[18px] mb-[22px] flex flex-wrap gap-1.5" role="group" aria-label="Show">
                    {FILTERS.map(({ subject, label }) => (
                        <ToggleChip
                            key={label}
                            size="sm"
                            pressed={filter === subject}
                            onPressedChange={() => setFilter(subject)}
                        >
                            {label}
                        </ToggleChip>
                    ))}
                </div>

                {days.length === 0 && (
                    <p className="text-sm text-muted-foreground">Nothing of this kind has changed yet.</p>
                )}

                {days.map(([day, items]) => (
                    <section key={day} className="mb-3.5" aria-label={dayLabel(day, today)}>
                        <h3 className="mb-2.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                            {dayLabel(day, today)}
                        </h3>
                        <ol className="flex flex-col">
                            {items.map((item, index) => (
                                <li
                                    key={item.id}
                                    className={cn(
                                        '-mx-3 rounded-xl px-3 pt-2.5',
                                        item.source && 'cursor-pointer',
                                        item.id === selected?.id &&
                                            'xl:bg-card xl:shadow-[0_0_0_1px_var(--color-border),0_1px_2px_rgb(0_0_0/0.04)]',
                                    )}
                                    onClick={() => item.source && setSelectedId(item.id)}
                                >
                                    <TimelineItem
                                        time={item.time}
                                        title={titleOf(item)}
                                        undone={item.undone_time !== null}
                                        last={index === items.length - 1}
                                        source={sourceLine(item)}
                                        action={<UndoAction item={item} />}
                                    />
                                </li>
                            ))}
                        </ol>
                    </section>
                ))}
            </div>
        </AppLayout>
    );
}

function UndoAction({ item }: { item: ActivityItem }) {
    const [undoing, setUndoing] = useState(false);

    if (item.undone_time !== null) {
        return <span className="text-muted-foreground">Undone</span>;
    }

    return (
        <button
            type="button"
            disabled={undoing}
            className="cursor-pointer underline underline-offset-3 hover:text-muted-foreground disabled:opacity-50"
            aria-label={`Undo: ${item.summary}`}
            onClick={(event) => {
                event.stopPropagation();
                router.post(`/activity/${item.id}/undo`, undefined, {
                    preserveScroll: true,
                    onStart: () => setUndoing(true),
                    onFinish: () => setUndoing(false),
                });
            }}
        >
            Undo
        </button>
    );
}

function SourcePanel({ item }: { item: ActivityItem }) {
    const source = item.source!;

    return (
        <div className="flex flex-col gap-3">
            <MessageBubble from="member" text={source.text} time={source.time} />
            {source.reply && <MessageBubble from="app" text={source.reply} />}
            <div>
                <Button variant="outline" size="sm" nativeButton={false} render={<Link href="/" />}>
                    Open in Thread
                </Button>
            </div>
        </div>
    );
}

function NoActivity() {
    return (
        <EmptyState
            title="No changes yet"
            action={
                <div className="flex flex-col items-center gap-5">
                    <div className="w-80 max-w-full text-left opacity-70" aria-hidden>
                        <TimelineItem
                            time="Example"
                            title="Logged lunch · 820 kcal, 38 g protein"
                            source="“lunch: cơm tấm sườn + trứng”"
                            action={<span className="underline underline-offset-3">Undo</span>}
                        />
                    </div>
                    <Button nativeButton={false} render={<Link href="/" />}>
                        Go to the Thread
                    </Button>
                </div>
            }
        >
            When the app logs a meal, a Workout or a Weigh-in, or remembers something you said, it shows up here with an
            Undo.
        </EmptyState>
    );
}

/** Entries the app logged read as "Logged lunch: …", "Logged Weigh-in 62.6 kg". */
function titleOf(item: ActivityItem) {
    if (item.action !== 'added' || !['meal', 'workout', 'weigh_in'].includes(item.subject)) {
        return item.summary;
    }
    const summary =
        item.subject === 'meal' ? item.summary.charAt(0).toLowerCase() + item.summary.slice(1) : item.summary;

    return `Logged ${summary}`;
}

function sourceLine(item: ActivityItem) {
    const parts = [];
    if (item.source) {
        parts.push(`“${item.source.text}”`);
    }
    if (item.undone_time) {
        parts.push(`you undid this at ${item.undone_time}`);
    }

    return parts.length > 0 ? parts.join(' · ') : undefined;
}

function groupByDay(items: ActivityItem[]) {
    const days: [string, ActivityItem[]][] = [];
    for (const item of items) {
        const last = days.at(-1);
        if (last && last[0] === item.day) {
            last[1].push(item);
        } else {
            days.push([item.day, [item]]);
        }
    }

    return days;
}

/** "Today · Wed 2 Dec" for today, "Monday · 30 Nov" before. */
function dayLabel(day: string, today: string) {
    const [year, month, date] = day.split('-').map(Number);
    const local = new Date(year, month - 1, date);
    const short = local.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });

    if (day === today) {
        return `Today · ${local.toLocaleDateString('en-GB', { weekday: 'short' })} ${short}`;
    }

    return `${local.toLocaleDateString('en-GB', { weekday: 'long' })} · ${short}`;
}

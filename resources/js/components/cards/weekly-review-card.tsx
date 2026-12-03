import { Check } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import type { Progress, WeeklyReviewCardData } from '@/components/thread/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

const kcal = (value: number) => value.toLocaleString('en');

/**
 * Weekly Review Card: the Sunday look back at the week, with On Track status, average eating against the Daily
 * Target, Workouts against the Training Plan, and the proposed Daily Target change with Apply and Keep as is.
 */
export function WeeklyReviewCard({ card, animated = true }: { card: WeeklyReviewCardData; animated?: boolean }) {
    const [busy, setBusy] = useState(false);
    const options = {
        preserveScroll: true,
        only: ['messages', 'today', 'context', 'weekly_reviews'],
        onStart: () => setBusy(true),
        onFinish: () => setBusy(false),
    };
    const proposal = card.proposal;
    const url = `/weekly-reviews/${card.weekly_review_id}/proposal`;

    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1',
                animated && 'motion-safe:animate-rise',
            )}
        >
            <header className="flex items-center justify-between gap-2 px-2.5 pt-1.5 pb-2">
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                    <span
                        className={cn(
                            'size-1.5 rounded-full',
                            card.status === 'on_track' && 'bg-success',
                            card.status === 'off_track' && 'bg-warning',
                            card.status === 'too_early' && 'bg-muted-foreground',
                        )}
                    />
                    {card.kicker}
                </span>
                {card.status === 'on_track' && <Badge tone="success">On Track</Badge>}
                {card.status === 'off_track' && <Badge tone="warning">Not on track</Badge>}
            </header>
            <div className="flex flex-col gap-3 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <h3 className="font-display text-lg leading-tight font-semibold tracking-tight">{card.title}</h3>
                <div className="flex flex-col gap-3">
                    <Stat label="Avg calories" value={card.calories} tone="bg-plate" empty={card.logged_days === 0} />
                    <Stat
                        label="Avg protein"
                        unit=" g"
                        value={card.protein}
                        tone="bg-foreground"
                        empty={card.logged_days === 0}
                    />
                    {card.planned_workouts !== null ? (
                        <Stat
                            label="Workouts"
                            value={{ eaten: card.workouts, target: card.planned_workouts }}
                            tone="bg-success"
                        />
                    ) : (
                        <div className="flex justify-between text-xs">
                            <span className="font-medium">Workouts</span>
                            <span className="text-muted-foreground tabular-nums">{card.workouts} logged</span>
                        </div>
                    )}
                </div>
                {card.logged_days > 0 && card.logged_days < 7 && (
                    <p className="text-xs text-muted-foreground">
                        Averages cover the {card.logged_days} {card.logged_days === 1 ? 'day' : 'days'} with meals
                        logged.
                    </p>
                )}
                {proposal && (
                    <div
                        className={cn(
                            'flex flex-col gap-0.5 rounded-[10px] bg-muted p-3',
                            (card.state === 'kept' || card.state === 'outdated' || card.state === 'undone') &&
                                'opacity-60',
                        )}
                    >
                        <span className="text-[11px] text-muted-foreground">Proposed change</span>
                        <span className="font-display text-base font-semibold tabular-nums">
                            {kcal(proposal.from)} → {kcal(proposal.to)} kcal a day (
                            {proposal.to > proposal.from ? '+' : '−'}
                            {kcal(Math.abs(proposal.to - proposal.from))})
                        </span>
                    </div>
                )}
            </div>
            {proposal && (
                <div className="flex items-center justify-end gap-2 px-1.5 pt-2 pb-1">
                    {card.state === 'pending' ? (
                        <>
                            <Button
                                variant="ghost"
                                size="sm"
                                disabled={busy}
                                onClick={() => router.delete(url, options)}
                            >
                                Keep as is
                            </Button>
                            <Button size="sm" disabled={busy} onClick={() => router.put(url, undefined, options)}>
                                <Check /> Apply
                            </Button>
                        </>
                    ) : (
                        <span className="px-2 py-1.5 text-xs text-muted-foreground">{outcome(card)}</span>
                    )}
                </div>
            )}
        </section>
    );
}

function outcome(card: WeeklyReviewCardData) {
    const proposal = card.proposal!;
    switch (card.state) {
        case 'applied':
            return `Applied. Your Daily Target is ${kcal(proposal.to)} kcal.`;
        case 'kept':
            return `Kept at ${kcal(proposal.from)} kcal.`;
        case 'undone':
            return `Undone. Back to ${kcal(proposal.from)} kcal.`;
        case 'outdated':
            return 'Your Daily Target has changed since.';
        default:
            return '';
    }
}

function Stat({
    label,
    unit = '',
    value,
    tone,
    empty = false,
}: {
    label: string;
    unit?: string;
    value: Progress;
    tone: string;
    empty?: boolean;
}) {
    const percent = value.target > 0 ? Math.min(100, (value.eaten / value.target) * 100) : 0;

    return (
        <div className="flex flex-col gap-1.5">
            <div className="flex justify-between text-xs">
                <span className="font-medium">{label}</span>
                <span className="text-muted-foreground tabular-nums">
                    {empty ? 'Nothing logged' : `${kcal(value.eaten)} / ${kcal(value.target)}${unit}`}
                </span>
            </div>
            <div
                role="progressbar"
                aria-label={label}
                aria-valuenow={Math.round(percent)}
                aria-valuemin={0}
                aria-valuemax={100}
                className="h-1.5 overflow-hidden rounded-full bg-muted"
            >
                <i className={cn('block h-full rounded-full', tone)} style={{ width: `${percent}%` }} />
            </div>
        </div>
    );
}

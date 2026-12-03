import { router } from '@inertiajs/react';
import { useState } from 'react';

import { weekdayShort, type DayOutline } from '@/components/plan/types';
import type { PlanCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

const OUTCOME: Record<Exclude<PlanCardData['state'], 'pending'>, string> = {
    saved: 'Saved as your plan',
    replaced: 'Replaced since',
    cancelled: 'Cancelled',
};

/**
 * Plan Card (Doop ConfirmCard with SetRows): a Training Plan read from the Thread, saved only when the Member
 * confirms. Cancel keeps the current plan.
 */
export function PlanCard({ card }: { card: PlanCardData }) {
    const [busy, setBusy] = useState(false);
    const options = {
        preserveScroll: true,
        only: ['messages'],
        onStart: () => setBusy(true),
        onFinish: () => setBusy(false),
    };
    const confirm = () => router.post(`/training-plans/${card.training_plan_id}/confirmation`, undefined, options);
    const cancel = () => router.delete(`/training-plans/${card.training_plan_id}`, options);

    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1 motion-safe:animate-rise',
                card.state === 'cancelled' && 'opacity-60',
            )}
        >
            <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <span className="size-1.5 rounded-full bg-foreground" />
                Training Plan
            </header>
            <div className="flex flex-col gap-3 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <div className="flex flex-col gap-1">
                    <h3 className="font-display text-lg leading-tight font-semibold">
                        {card.replaces ? `Switch to ${card.name}` : card.name}, {card.days.length}{' '}
                        {card.days.length === 1 ? 'day' : 'days'}
                    </h3>
                    {card.replaces && (
                        <p className="text-sm text-muted-foreground">
                            Replaces {card.replaces}. Workouts you already logged stay as they are.
                        </p>
                    )}
                </div>
                <div className="flex flex-col divide-y rounded-xl border">
                    {card.days.map((day) => (
                        <DayRow key={day.id} day={day} />
                    ))}
                </div>
            </div>
            <div className="flex items-center justify-end gap-2 px-1.5 pt-2 pb-1">
                {card.state === 'pending' ? (
                    <>
                        <Button variant="ghost" size="sm" onClick={cancel} disabled={busy}>
                            Cancel
                        </Button>
                        <Button size="sm" onClick={confirm} disabled={busy}>
                            {card.replaces ? 'Switch plan' : 'Save plan'}
                        </Button>
                    </>
                ) : (
                    <span className="px-2 py-1.5 text-xs text-muted-foreground">{OUTCOME[card.state]}</span>
                )}
            </div>
        </section>
    );
}

function DayRow({ day }: { day: DayOutline }) {
    return (
        <div
            className="flex items-center justify-between gap-3 px-3 py-2.5"
            title={day.exercises.map((e) => e.name).join(', ')}
        >
            <span className="truncate text-sm">
                {weekdayShort(day.weekday)} · {day.name}
            </span>
            <span className="flex-none rounded-md border px-1.5 py-0.5 font-mono text-xs text-muted-foreground">
                {day.exercises.length} {day.exercises.length === 1 ? 'exercise' : 'exercises'}
            </span>
        </div>
    );
}

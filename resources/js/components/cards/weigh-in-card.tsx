import { ArrowUturnCcwLeft } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import NumberFlow from '@number-flow/react';
import { useEffect, useState } from 'react';

import type { WeighInCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

const kg = { maximumFractionDigits: 1 } as const;

/**
 * Weigh-in Card: the logged weight, the change this week, the 7-day average, and Undo. A Card that just arrived
 * rolls its numbers in with number-flow; Cards already in the Thread show them still.
 */
export function WeighInCard({ card, fresh = false }: { card: WeighInCardData; fresh?: boolean }) {
    const [undoing, setUndoing] = useState(false);
    const weight = useArrival(card.weight_kg, fresh);
    const change = useArrival(card.change_week ?? 0, fresh);
    const average = useArrival(card.average_7d, fresh);

    const undo = () =>
        router.post(`/activity/${card.activity_id}/undo`, undefined, {
            preserveScroll: true,
            only: ['messages'],
            onStart: () => setUndoing(true),
            onFinish: () => setUndoing(false),
        });

    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1 motion-safe:animate-rise',
                card.undone && 'opacity-60',
            )}
        >
            <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <span className="size-1.5 rounded-full bg-muted-foreground" />
                Weigh-in · {card.time}
            </header>
            <div className="flex flex-col gap-1.5 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <div className="flex items-baseline justify-between gap-2">
                    <div className="font-display text-4xl leading-none font-semibold tracking-tight tabular-nums">
                        <NumberFlow value={weight} format={kg} />
                        <small className="ml-1 text-lg font-medium tracking-normal text-muted-foreground">kg</small>
                    </div>
                    {card.change_week !== null && (
                        <span
                            className={cn(
                                'text-sm font-medium',
                                card.change_week >= 0 ? 'text-success' : 'text-muted-foreground',
                            )}
                        >
                            <NumberFlow
                                value={change}
                                format={{ ...kg, signDisplay: 'exceptZero' }}
                                suffix=" kg this week"
                            />
                        </span>
                    )}
                </div>
                <span className="text-xs text-muted-foreground">
                    7-day average <NumberFlow value={average} format={kg} suffix=" kg" />
                </span>
            </div>
            <div className="flex justify-end px-1.5 pt-2 pb-1">
                {card.undone ? (
                    <span className="px-2 py-1.5 text-xs text-muted-foreground">Undone</span>
                ) : (
                    <Button variant="outline" size="sm" onClick={undo} disabled={undoing}>
                        <ArrowUturnCcwLeft /> Undo
                    </Button>
                )}
            </div>
        </section>
    );
}

/** Starts at 0 when `animate` is set, then moves to `value` so NumberFlow rolls the digits in. */
function useArrival(value: number, animate: boolean) {
    const [shown, setShown] = useState(animate ? 0 : value);
    useEffect(() => setShown(value), [value]);

    return shown;
}

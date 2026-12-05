import NumberFlow from '@number-flow/react';

import { CardShell, EntryActions } from '@/components/cards/card-shell';
import type { WeighInCardData } from '@/components/thread/types';
import { useArrival } from '@/hooks/use-arrival';
import { cn } from '@/lib/utils';

const kg = { maximumFractionDigits: 1 } as const;

/**
 * Weigh-in Card: the logged weight, the change this week, the 7-day average, and Undo. A Card that just arrived
 * rolls its numbers in with number-flow; Cards already in the Thread show them still.
 */
export function WeighInCard({ card, fresh = false }: { card: WeighInCardData; fresh?: boolean }) {
    const weight = useArrival(card.weight_kg, fresh);
    const change = useArrival(card.change_week ?? 0, fresh);
    const average = useArrival(card.average_7d, fresh);

    return (
        <CardShell
            kicker={`Weigh-in · ${card.time}`}
            dimmed={card.undone}
            footer={<EntryActions activityId={card.activity_id} at={card.at} undone={card.undone} />}
        >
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
        </CardShell>
    );
}

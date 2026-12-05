import NumberFlow from '@number-flow/react';

import { CardShell, EntryActions } from '@/components/cards/card-shell';
import type { WeighInCardData } from '@/components/thread/types';
import { useArrival } from '@/hooks/use-arrival';
import { useUnits, weightUnit, weightValue } from '@/lib/units';
import { cn } from '@/lib/utils';

const kg = { maximumFractionDigits: 1 } as const;

/**
 * Weigh-in Card: the logged weight, the change this week, the 7-day average, and Undo. A Card that just arrived
 * rolls its numbers in with number-flow; Cards already in the Thread show them still.
 */
export function WeighInCard({ card, fresh = false }: { card: WeighInCardData; fresh?: boolean }) {
    const units = useUnits();
    const unit = weightUnit(units);
    const weight = useArrival(weightValue(card.weight_kg, units), fresh);
    const change = useArrival(weightValue(card.change_week ?? 0, units), fresh);
    const average = useArrival(weightValue(card.average_7d, units), fresh);
    const pounds = Math.round(weight);

    return (
        <CardShell
            kicker={`Weigh-in · ${card.time}`}
            dimmed={card.undone}
            footer={<EntryActions activityId={card.activity_id} at={card.at} undone={card.undone} />}
        >
            <div className="flex items-baseline justify-between gap-2">
                <div className="font-display text-4xl leading-none font-semibold tracking-tight tabular-nums">
                    {units === 'stone' ? (
                        <>
                            <NumberFlow value={Math.floor(pounds / 14)} />
                            <small className="mr-2 ml-1 text-lg font-medium tracking-normal text-muted-foreground">
                                st
                            </small>
                            <NumberFlow value={pounds % 14} />
                            <small className="ml-1 text-lg font-medium tracking-normal text-muted-foreground">lb</small>
                        </>
                    ) : (
                        <>
                            <NumberFlow value={weight} format={kg} />
                            <small className="ml-1 text-lg font-medium tracking-normal text-muted-foreground">
                                {unit}
                            </small>
                        </>
                    )}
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
                            suffix={` ${unit} this week`}
                        />
                    </span>
                )}
            </div>
            <span className="text-xs text-muted-foreground">
                7-day average <NumberFlow value={average} format={kg} suffix={` ${unit}`} />
            </span>
        </CardShell>
    );
}

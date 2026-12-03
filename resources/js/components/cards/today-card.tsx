import NumberFlow from '@number-flow/react';

import { CardShell } from '@/components/cards/card-shell';
import type { Progress, TodayCardData } from '@/components/thread/types';
import { useArrival } from '@/hooks/use-arrival';
import { cn } from '@/lib/utils';

const dayLabel = new Intl.DateTimeFormat('en-GB', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    timeZone: 'UTC',
});

/** Today Card: what is left of the Daily Target for the Day, with calorie and protein bars. */
export function TodayCard({ card, fresh = false }: { card: TodayCardData; fresh?: boolean }) {
    const kcal = card.kcal ?? { eaten: 0, target: 0 };
    const protein = card.protein ?? { eaten: 0, target: 0 };
    const kcalLeft = Math.max(0, kcal.target - kcal.eaten);
    const proteinLeft = Math.max(0, protein.target - protein.eaten);
    const left = useArrival(kcalLeft, fresh);

    return (
        <CardShell kicker={`Today · ${dayLabel.format(new Date(`${card.day}T00:00:00Z`))}`}>
            <div className="font-display text-2xl leading-tight font-semibold tracking-tight tabular-nums">
                {kcalLeft > 0 ? <NumberFlow value={left} suffix=" kcal to go" /> : 'Calories done for today'}
            </div>
            <p className="mb-1.5 text-sm text-muted-foreground">
                {proteinLeft > 0 ? `${proteinLeft} g protein to go.` : 'Protein target met.'}
            </p>
            <div className="flex flex-col gap-3">
                <Bar label="Calories" unit="" value={kcal} tone="bg-plate" fresh={fresh} />
                <Bar label="Protein" unit=" g" value={protein} tone="bg-success" fresh={fresh} />
            </div>
        </CardShell>
    );
}

function Bar({
    label,
    unit,
    value,
    tone,
    fresh,
}: {
    label: string;
    unit: string;
    value: Progress;
    tone: string;
    fresh: boolean;
}) {
    const percent = value.target > 0 ? Math.min(100, (value.eaten / value.target) * 100) : 0;
    const width = useArrival(percent, fresh);

    return (
        <div className="flex flex-col gap-1.5">
            <div className="flex justify-between text-xs">
                <span className="font-medium">{label}</span>
                <span className="text-muted-foreground tabular-nums">
                    {value.eaten.toLocaleString('en')} / {value.target.toLocaleString('en')}
                    {unit}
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
                <i
                    className={cn('block h-full rounded-full transition-[width] duration-700 ease-out', tone)}
                    style={{ width: `${width}%` }}
                />
            </div>
        </div>
    );
}

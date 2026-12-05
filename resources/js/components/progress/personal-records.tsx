import { Medal } from '@gravity-ui/icons';

import { Badge } from '@/components/ui/badge';
import { formatLoad, useUnits } from '@/lib/units';
import { cn } from '@/lib/utils';

import { formatDay, type Strength } from './types';

/** Each Exercise's best set, newest PRs marked. Choosing one shows its chart. */
export function PersonalRecords({
    strength,
    selected,
    onSelect,
}: {
    strength: Strength[];
    selected: number | undefined;
    onSelect: (id: number) => void;
}) {
    const units = useUnits();
    return (
        <section className="flex flex-col gap-2">
            <h2 className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                Personal records
            </h2>
            {strength.length === 0 ? (
                <p className="rounded-xl border border-dashed px-4 py-6 text-center text-sm text-muted-foreground">
                    Your best set for each Exercise lands here after your first Workout.
                </p>
            ) : (
                <div className="flex flex-col overflow-hidden rounded-xl border bg-muted">
                    {strength.map((exercise) => (
                        <button
                            key={exercise.id}
                            type="button"
                            onClick={() => onSelect(exercise.id)}
                            aria-pressed={exercise.id === selected}
                            className={cn(
                                'flex cursor-pointer items-center gap-2.5 border-t px-3 py-2.5 text-left text-sm outline-none first:border-t-0 hover:bg-accent focus-visible:bg-accent',
                                exercise.id === selected && 'bg-card',
                            )}
                        >
                            <span
                                className={cn(
                                    'flex size-5 shrink-0 items-center justify-center rounded-full [&_svg]:size-3',
                                    exercise.new_record
                                        ? 'bg-plate text-plate-foreground'
                                        : 'bg-foreground text-background',
                                )}
                            >
                                <Medal />
                            </span>
                            <span className="min-w-0 flex-1 truncate font-medium">{exercise.name}</span>
                            {exercise.new_record && (
                                <Badge tone="accent" appearance="solid" className="h-5 px-1.5 text-[10px] font-bold">
                                    PR
                                </Badge>
                            )}
                            <span className="shrink-0 rounded-md border bg-card px-2 py-0.5 font-mono text-xs tabular-nums">
                                {exercise.best.weight_kg === null
                                    ? `${exercise.best.reps} reps`
                                    : `${formatLoad(exercise.best.weight_kg, units)}×${exercise.best.reps}`}{' '}
                                · {formatDay(exercise.best.day)}
                            </span>
                        </button>
                    ))}
                </div>
            )}
        </section>
    );
}

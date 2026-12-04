import { ArrowUturnCcwLeft } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import { SetRow, SetRows } from '@/components/cards/set-row';
import { setsLabel } from '@/components/plan/types';
import type { WorkoutCardData, WorkoutSetData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { formatLoad, type Units, useUnits } from '@/lib/units';
import { cn } from '@/lib/utils';

/** Workout Card: each Exercise with its sets in set notation, the note, and Undo. */
export function WorkoutCard({ card }: { card: WorkoutCardData }) {
    const units = useUnits();
    const [undoing, setUndoing] = useState(false);
    const sets = card.exercises.reduce((total, exercise) => total + exercise.sets.length, 0);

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
                Workout · {card.time}
            </header>
            <div className="flex flex-col gap-2 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <h3 className="mb-0.5 font-display text-lg font-semibold tracking-tight">
                    {card.planned
                        ? `${card.planned.day_name} · ${card.planned.done} of ${card.planned.total} done`
                        : `${plural(card.exercises.length, 'Exercise')} · ${plural(sets, 'set')}`}
                </h3>
                <SetRows>
                    {card.exercises.map((exercise, index) => (
                        <SetRow
                            key={`${exercise.exercise_id}-${index}`}
                            exercise={exercise.name}
                            sets={setNotation(exercise.sets, units)}
                            badge={exercise.new ? 'New' : undefined}
                        />
                    ))}
                    {card.planned?.remaining.map((exercise, index) => (
                        <SetRow
                            key={`planned-${index}`}
                            exercise={exercise.name}
                            sets={setsLabel(exercise, units)}
                            status="planned"
                        />
                    ))}
                </SetRows>
                {card.planned && (
                    <p className="mt-0.5 text-xs text-muted-foreground">
                        {card.planned.done} of {plural(card.planned.total, 'planned exercise')} done
                    </p>
                )}
                {card.note && <p className="mt-0.5 text-xs text-muted-foreground">Note: {card.note}</p>}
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

/** "80×8 · 80×8 · 80×7"; a bodyweight set is "×10". */
export function setNotation(sets: WorkoutSetData[], units: Units) {
    return sets
        .map((set) => `${set.weight_kg === null ? '' : formatLoad(set.weight_kg, units)}×${set.reps}`)
        .join(' · ');
}

function plural(count: number, noun: string) {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

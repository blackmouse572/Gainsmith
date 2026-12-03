import { ArrowUturnCcwLeft } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import { SetRow, SetRows } from '@/components/cards/set-row';
import { setsLabel } from '@/components/plan/types';
import type { WorkoutCardData, WorkoutSetData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { formatKg } from '@/lib/format';
import { cn } from '@/lib/utils';

/**
 * Workout Card: each Exercise with its sets in set notation, the note, and Undo. With a Planned Day, each Exercise shows
 * its target and the planned Exercises not done yet today follow as planned rows.
 */
export function WorkoutCard({ card }: { card: WorkoutCardData }) {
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
                {card.planned && <> · {card.planned.name}</>}
            </header>
            <div className="flex flex-col gap-2 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <h3 className="mb-0.5 font-display text-lg font-semibold tracking-tight">
                    {plural(card.exercises.length, 'Exercise')} · {plural(sets, 'set')}
                </h3>
                {card.planned && (
                    <p className="-mt-1 text-xs text-muted-foreground">
                        {card.planned.total - card.planned.left.length} of {card.planned.total} planned done today
                    </p>
                )}
                <SetRows>
                    {card.exercises.map((exercise, index) => (
                        <SetRow
                            key={`${exercise.exercise_id}-${index}`}
                            exercise={exercise.name}
                            sets={setNotation(exercise.sets)}
                            target={exercise.target ? `Plan ${setsLabel(exercise.target)}` : undefined}
                            badge={exercise.new ? 'New' : undefined}
                        />
                    ))}
                    {card.planned?.left.map((target, index) => (
                        <SetRow
                            key={`planned-${index}`}
                            exercise={target.name}
                            sets={setsLabel(target)}
                            status="planned"
                        />
                    ))}
                </SetRows>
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

/** "80×8 · 80×8 · 80×7", or "80×8×3" when every set is the same; a bodyweight set is "×10". */
export function setNotation(sets: WorkoutSetData[]) {
    const notation = sets.map((set) => `${set.weight_kg === null ? '' : formatKg(set.weight_kg)}×${set.reps}`);
    if (notation.length > 1 && notation.every((set) => set === notation[0])) {
        return `${notation[0]}×${notation.length}`;
    }

    return notation.join(' · ');
}

function plural(count: number, noun: string) {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

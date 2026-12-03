import type { ComponentProps } from 'react';

import { setsLabel, type ExerciseTarget } from '@/components/plan/types';
import { cn } from '@/lib/utils';

/** Doop "SetRow": a planned exercise with its weight × reps × sets in a mono chip. */
export function SetRow({ exercise, done = false }: { exercise: ExerciseTarget; done?: boolean }) {
    return (
        <div data-slot="set-row" className="flex items-center gap-2.5 px-3 py-2.5">
            <span
                aria-hidden
                className={cn(
                    'size-4 flex-none rounded-full border border-dashed border-muted-foreground/50',
                    done && 'border-solid border-foreground bg-foreground',
                )}
            />
            <span className={cn('min-w-0 flex-1 truncate text-sm', !done && 'text-muted-foreground')}>
                {exercise.name}
            </span>
            <span className="flex-none rounded-md border bg-card px-1.5 py-0.5 font-mono text-xs tabular-nums">
                {setsLabel(exercise)}
            </span>
        </div>
    );
}

/** SetRows stacked in one bordered block with hairlines between them. */
export function SetRows({ className, ...props }: ComponentProps<'div'>) {
    return <div className={cn('flex flex-col divide-y rounded-xl border', className)} {...props} />;
}

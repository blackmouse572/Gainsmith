import { Check } from '@gravity-ui/icons';

import { cn } from '@/lib/utils';

export type SetRowStatus = 'done' | 'planned' | 'pr' | 'missed';

/**
 * One Exercise inside a Workout or Plan Card: a status mark, the name and its sets in mono set notation.
 * Rows stack into one block inside a SetRows group, where neighbours share a hairline.
 */
export function SetRow({
    exercise,
    sets,
    status = 'done',
    target,
    badge,
}: {
    exercise: string;
    sets: string;
    status?: SetRowStatus;
    /** What the Planned Day asked for, like "Plan 80×8×3". */
    target?: string;
    badge?: string;
}) {
    const muted = status === 'planned' || status === 'missed';

    return (
        <div
            data-slot="set-row"
            data-status={status}
            className={cn(
                'flex w-full items-center gap-2 rounded-[10px] border px-2.5 py-2',
                status === 'planned' ? 'bg-card' : 'bg-muted',
            )}
        >
            <span
                className={cn(
                    'grid size-[18px] flex-none place-items-center rounded-full text-background [&_svg]:size-[11px]',
                    status === 'done' && 'bg-foreground',
                    status === 'pr' && 'bg-plate',
                    status === 'missed' && 'bg-border',
                    status === 'planned' && 'border-[1.5px] border-dashed border-input',
                )}
            >
                {!muted && <Check />}
            </span>
            <span className="flex min-w-0 flex-1 flex-col">
                <span
                    className={cn(
                        'truncate text-sm font-medium',
                        muted && 'text-muted-foreground',
                        status === 'missed' && 'line-through',
                    )}
                >
                    {exercise}
                </span>
                {target && <span className="truncate font-mono text-[11px] text-muted-foreground">{target}</span>}
            </span>
            {status === 'pr' && (
                <span className="flex-none rounded-full bg-plate px-1.5 py-0.5 text-[10px] font-bold tracking-wide text-plate-foreground">
                    PR
                </span>
            )}
            {badge && (
                <span className="flex-none rounded-full bg-secondary px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
                    {badge}
                </span>
            )}
            <span
                className={cn(
                    'flex-none rounded-md border bg-card px-1.5 py-0.5 font-mono text-xs whitespace-nowrap',
                    muted && 'text-muted-foreground',
                )}
            >
                {sets}
            </span>
        </div>
    );
}

export function SetRows({ children }: { children: React.ReactNode }) {
    return (
        <div className="flex flex-col [&>[data-slot=set-row]:not(:first-child)]:rounded-t-none [&>[data-slot=set-row]:not(:first-child)]:border-t-0 [&>[data-slot=set-row]:not(:last-child)]:rounded-b-none">
            {children}
        </div>
    );
}

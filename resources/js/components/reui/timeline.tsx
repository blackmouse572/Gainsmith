import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

/**
 * Doop "TimelineItem" (after ReUI's Timeline, hand-written while the registry is unreachable): one change with its
 * time, what changed, where it came from and an action. Undone items strike the title and grey the node.
 */
export function TimelineItem({
    time,
    title,
    source,
    action,
    undone = false,
    last = false,
}: {
    time: string;
    title: string;
    source?: ReactNode;
    action?: ReactNode;
    undone?: boolean;
    last?: boolean;
}) {
    return (
        <div data-state={undone ? 'undone' : 'active'} className="group/tli flex w-full gap-3">
            <div className="flex w-3 flex-col items-center pt-[5px]" aria-hidden>
                <span className="size-2.5 shrink-0 rounded-full bg-foreground group-data-[state=undone]/tli:bg-muted-foreground/30" />
                {!last && <span className="mt-1 min-h-9 w-[1.5px] flex-1 bg-border" />}
            </div>
            <div className="flex min-w-0 flex-1 flex-col gap-0.5 pb-4">
                <span className="text-[11px] text-muted-foreground tabular-nums">{time}</span>
                <span className="text-sm font-medium text-pretty group-data-[state=undone]/tli:text-muted-foreground group-data-[state=undone]/tli:line-through">
                    {title}
                </span>
                {source && <span className="text-xs text-pretty text-muted-foreground">{source}</span>}
            </div>
            {action && <div className={cn('shrink-0 pt-4 text-xs font-medium')}>{action}</div>}
        </div>
    );
}

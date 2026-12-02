import type { ComponentProps, ReactNode } from 'react';

import { cn } from '@/lib/utils';

/** Stacks ListRows into one block: the first and last rows round the corners and neighbours share a hairline. */
export function ItemGroup({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div
            data-slot="item-group"
            className={cn(
                'flex flex-col [&>[data-slot=list-row]:not(:first-child)]:rounded-t-none [&>[data-slot=list-row]:not(:first-child)]:border-t-0 [&>[data-slot=list-row]:not(:last-child)]:rounded-b-none',
                className,
            )}
            {...props}
        />
    );
}

export function ListRow({ title, meta, trailing }: { title: ReactNode; meta?: ReactNode; trailing?: ReactNode }) {
    return (
        <div
            data-slot="list-row"
            className="flex items-center justify-between gap-3 rounded-xl border bg-card py-[11px] pr-3 pl-3.5"
        >
            <div className="flex min-w-0 flex-col gap-0.5">
                <span className="text-sm font-medium">{title}</span>
                {meta && <span className="text-xs text-muted-foreground">{meta}</span>}
            </div>
            {trailing && (
                <span className="inline-flex h-[26px] flex-none items-center rounded-full border bg-muted px-2.5 text-xs font-medium tabular-nums">
                    {trailing}
                </span>
            )}
        </div>
    );
}

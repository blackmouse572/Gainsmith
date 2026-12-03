import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

type LegendItem = { label: string; mark: 'dot' | 'line' | 'dashed' | 'square'; color: string; faded?: boolean };

export function ChartLegend({ items }: { items: (LegendItem | false | null)[] }) {
    return (
        <ul className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
            {items.filter(Boolean).map((item) => {
                const { label, mark, color, faded } = item as LegendItem;
                return (
                    <li key={label} className="flex items-center gap-1.5">
                        <span
                            aria-hidden
                            className={cn(
                                'shrink-0',
                                mark === 'dot' && 'size-2 rounded-full',
                                mark === 'square' && 'size-2 rounded-[2px]',
                                mark === 'line' && 'h-0.5 w-3.5 rounded-full',
                                mark === 'dashed' && 'h-0 w-3.5 border-t-2 border-dashed',
                                faded && 'opacity-40',
                            )}
                            style={mark === 'dashed' ? { borderColor: color } : { background: color }}
                        />
                        {label}
                    </li>
                );
            })}
        </ul>
    );
}

/** What fills an empty chart: what to log, and a way to go and log it. */
export function ChartEmpty({
    icon,
    title,
    children,
    action,
}: {
    icon: ReactNode;
    title: string;
    children: ReactNode;
    action?: ReactNode;
}) {
    return (
        <div className="flex flex-col items-center gap-2 px-4 py-10 text-center">
            <span className="flex size-11 items-center justify-center rounded-xl border bg-muted text-foreground shadow-[inset_0_1px_0_rgb(255_255_255/0.6)] [&_svg]:size-5">
                {icon}
            </span>
            <p className="mt-1 font-display text-base font-semibold">{title}</p>
            <p className="max-w-sm text-sm text-pretty text-muted-foreground">{children}</p>
            {action && <div className="mt-2">{action}</div>}
        </div>
    );
}

export function StatTile({ value, label }: { value: ReactNode; label: ReactNode }) {
    return (
        <div className="flex flex-col gap-0.5 rounded-lg bg-muted px-3 py-2.5">
            <span className="font-display text-lg leading-tight font-semibold tabular-nums">{value}</span>
            <span className="text-xs text-muted-foreground">{label}</span>
        </div>
    );
}

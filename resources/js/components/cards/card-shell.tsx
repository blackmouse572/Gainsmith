import { ArrowUturnCcwLeft } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** The shared Card frame from D3: a kicker on the muted tray, a raised surface, and an optional footer. */
export function CardShell({
    kicker,
    badge,
    footer,
    dimmed = false,
    accent = false,
    children,
}: {
    kicker: string;
    /** The plate-red kicker dot that marks a Card the coach is offering, not one that records. */
    accent?: boolean;
    badge?: ReactNode;
    footer?: ReactNode;
    dimmed?: boolean;
    children: ReactNode;
}) {
    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1 motion-safe:animate-rise',
                dimmed && 'opacity-60',
            )}
        >
            <header className="flex items-center justify-between gap-2 px-2.5 pt-1.5 pb-2">
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                    <span className={cn('size-1.5 rounded-full', accent ? 'bg-plate' : 'bg-muted-foreground')} />
                    {kicker}
                </span>
                {badge}
            </header>
            <div className="flex flex-col gap-1.5 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                {children}
            </div>
            {footer && <div className="flex justify-end px-1.5 pt-2 pb-1">{footer}</div>}
        </section>
    );
}

/** Undo for the Entry a Card shows, or "Undone" once it is. */
export function UndoButton({ activityId, undone }: { activityId: number; undone: boolean }) {
    const [undoing, setUndoing] = useState(false);

    if (undone) {
        return <span className="px-2 py-1.5 text-xs text-muted-foreground">Undone</span>;
    }

    return (
        <Button
            variant="outline"
            size="sm"
            disabled={undoing}
            onClick={() =>
                router.post(`/activity/${activityId}/undo`, undefined, {
                    preserveScroll: true,
                    only: ['messages', 'today'],
                    onStart: () => setUndoing(true),
                    onFinish: () => setUndoing(false),
                })
            }
        >
            <ArrowUturnCcwLeft /> Undo
        </Button>
    );
}

import { ArrowUturnCcwLeft, Clock } from '@gravity-ui/icons';
import { router, usePage } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import type { ComposerInfo } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverDescription, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import { localNow } from '@/lib/format';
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

/** The footer of a Card that logged an Entry: Change time while it can still move, then Undo. */
export function EntryActions({ activityId, at, undone }: { activityId: number; at: string | null; undone: boolean }) {
    return (
        <div className="flex items-center gap-1.5">
            {at && !undone && <ChangeTimeButton activityId={activityId} at={at} />}
            <UndoButton activityId={activityId} undone={undone} />
        </div>
    );
}

/** Moves the Entry to another Day or time, within the Days an Entry may be backdated. Undo in Activity puts it back. */
function ChangeTimeButton({ activityId, at }: { activityId: number; at: string }) {
    const { composer } = usePage<{ composer?: ComposerInfo }>().props;
    const [open, setOpen] = useState(false);
    const [draft, setDraft] = useState(at);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string>();
    const now = composer ? localNow(composer.time_zone) : undefined;

    const save = () =>
        router.put(
            `/activity/${activityId}/time`,
            { at: draft },
            {
                preserveScroll: true,
                only: ['messages', 'today', 'context'],
                onStart: () => {
                    setSaving(true);
                    setError(undefined);
                },
                onSuccess: () => setOpen(false),
                onError: (errors) => setError(errors.at),
                onFinish: () => setSaving(false),
            },
        );

    return (
        <Popover
            open={open}
            onOpenChange={(next) => {
                if (next) {
                    setDraft(at);
                    setError(undefined);
                }
                setOpen(next);
            }}
        >
            <PopoverTrigger render={<Button variant="ghost" size="sm" />}>
                <Clock /> Change time
            </PopoverTrigger>
            <PopoverContent side="top" align="end">
                <div className="flex flex-col gap-0.5">
                    <PopoverTitle>Change time</PopoverTitle>
                    <PopoverDescription>
                        Move this to when it really happened. You can undo it in Activity.
                    </PopoverDescription>
                </div>
                <label htmlFor={`entry-time-${activityId}`} className="sr-only">
                    Day and time
                </label>
                <Input
                    id={`entry-time-${activityId}`}
                    type="datetime-local"
                    value={draft}
                    min={composer?.earliest}
                    max={now}
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => setDraft(event.target.value)}
                />
                {error && <p className="text-xs text-destructive">{error}</p>}
                <div className="flex justify-end">
                    <Button size="sm" disabled={saving || !draft || draft === at} onClick={save}>
                        Save
                    </Button>
                </div>
            </PopoverContent>
        </Popover>
    );
}

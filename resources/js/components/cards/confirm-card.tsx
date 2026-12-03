import { router } from '@inertiajs/react';
import { useState } from 'react';

import type { ConfirmCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** Confirm Card: the app asks before a big change, here a repeating Check-in. Confirm starts it; Cancel drops it. */
export function ConfirmCard({ card }: { card: ConfirmCardData }) {
    const [busy, setBusy] = useState(false);
    const options = {
        preserveScroll: true,
        only: ['messages'],
        onStart: () => setBusy(true),
        onFinish: () => setBusy(false),
    };

    const confirm = () => router.post(`/check-ins/${card.check_in_id}/confirmation`, undefined, options);
    const cancel = () => router.delete(`/check-ins/${card.check_in_id}`, options);

    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1 motion-safe:animate-rise',
                card.state === 'cancelled' && 'opacity-60',
            )}
        >
            <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <span className="size-1.5 rounded-full bg-foreground" />
                Please confirm
            </header>
            <div className="flex flex-col gap-2 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <h3 className="font-display text-lg leading-tight font-semibold tracking-tight">{card.title}</h3>
                <p className="text-sm text-muted-foreground">{card.text}</p>
            </div>
            <div className="flex items-center justify-end gap-2 px-1.5 pt-2 pb-1">
                {card.state === 'pending' ? (
                    <>
                        <Button variant="ghost" size="sm" onClick={cancel} disabled={busy}>
                            Cancel
                        </Button>
                        <Button size="sm" onClick={confirm} disabled={busy}>
                            Confirm
                        </Button>
                    </>
                ) : (
                    <span className="px-2 py-1.5 text-xs text-muted-foreground">
                        {card.state === 'confirmed' ? 'Confirmed. Change it in Settings.' : 'Not set up'}
                    </span>
                )}
            </div>
        </section>
    );
}

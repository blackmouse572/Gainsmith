import { Pencil } from '@gravity-ui/icons';
import { Link } from '@inertiajs/react';

import type { FixAiKeyCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/**
 * Fix your AI key Card: the provider rejected the key or ran out of credit. The Member's message is kept and sent
 * again once a working key is saved or the connection test passes.
 */
export function FixKeyCard({ card }: { card: FixAiKeyCardData }) {
    return (
        <section
            className={cn(
                'flex w-full max-w-md flex-col rounded-[18px] border p-1 motion-safe:animate-rise',
                card.fixed ? 'bg-muted' : 'border-destructive/25 bg-destructive/7',
            )}
        >
            <header
                className={cn(
                    'flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide uppercase',
                    card.fixed ? 'text-muted-foreground' : 'text-destructive',
                )}
            >
                <span className={cn('size-1.5 rounded-full', card.fixed ? 'bg-muted-foreground' : 'bg-destructive')} />
                {card.fixed ? 'Key fixed' : "Can't reach your AI"}
            </header>
            <div className="flex flex-col gap-2 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <h3 className="font-display text-lg leading-tight font-semibold tracking-tight">{card.title}</h3>
                <p className="text-sm text-muted-foreground">
                    {card.fixed ? 'Your key works again, so I picked your message back up.' : card.text}
                </p>
            </div>
            {!card.fixed && (
                <div className="flex justify-end px-1.5 pt-2 pb-1">
                    <Button size="sm" nativeButton={false} render={<Link href="/settings/ai" />}>
                        <Pencil /> Fix your AI key
                    </Button>
                </div>
            )}
        </section>
    );
}

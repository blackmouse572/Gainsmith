import { Cpus, Thunderbolt } from '@gravity-ui/icons';
import type { ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

import { type Provider, providers } from './types';

const icons: Record<Provider, typeof Cpus> = { open_router: Cpus, deep_seek: Thunderbolt };

/** Doop "IntegrationCard": a provider with its pitch or status and one action. */
export function ProviderCard({
    provider,
    meta,
    connected = false,
    action,
    compact = false,
}: {
    provider: Provider;
    meta?: ReactNode;
    connected?: boolean;
    action?: ReactNode;
    compact?: boolean;
}) {
    const Icon = icons[provider];

    return (
        <div data-slot="provider-card" className="flex items-center gap-3.5 rounded-xl border bg-card p-4">
            {!compact && (
                <span className="relative grid size-10 flex-none place-items-center rounded-lg border bg-background text-plate [&_svg]:size-5">
                    <Icon />
                    {connected && (
                        <span className="absolute -top-0.5 -right-0.5 size-2.5 rounded-full border-2 border-card bg-success" />
                    )}
                </span>
            )}
            <div className={cn('flex min-w-0 flex-1 flex-col gap-0.5')}>
                <span className="flex items-center gap-2 text-sm font-semibold">
                    {providers[provider].name}
                    {connected && (
                        <Badge tone="success" className="h-5 px-2 text-[11px]">
                            Connected
                        </Badge>
                    )}
                </span>
                {meta && <span className="text-xs text-muted-foreground">{meta}</span>}
            </div>
            {action}
        </div>
    );
}

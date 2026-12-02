import type { ReactNode } from 'react';

import { IconStack } from '@/components/app/icon-stack';

export function EmptyState({ title, children, action }: { title: string; children: ReactNode; action?: ReactNode }) {
    return (
        <div className="mx-auto flex max-w-lg flex-col items-center gap-3 px-6 py-16 text-center">
            <IconStack />
            <h2 className="mt-2 font-display text-2xl leading-tight font-semibold tracking-tight text-balance">
                {title}
            </h2>
            <p className="text-sm text-pretty text-muted-foreground">{children}</p>
            {action && <div className="mt-3">{action}</div>}
        </div>
    );
}

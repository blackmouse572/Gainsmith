import { Bookmark } from '@gravity-ui/icons';
import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

/** Doop "RememberedNote": shown when something the Member said is saved as a Memory, with a link to Context. */
export function RememberedNote({
    children,
    href = '/context',
    className,
}: {
    children: ReactNode;
    href?: string | null;
    className?: string;
}) {
    return (
        <div
            className={cn(
                'inline-flex items-center gap-1.5 rounded-2xl bg-success/10 px-3 py-1.5 text-xs text-success',
                className,
            )}
        >
            <Bookmark className="size-3.5 shrink-0" />
            <span>
                Remembered: <b className="font-medium">{children}</b>
            </span>
            {href && (
                <Link href={href} className="ml-1 underline underline-offset-2 opacity-80">
                    View
                </Link>
            )}
        </div>
    );
}

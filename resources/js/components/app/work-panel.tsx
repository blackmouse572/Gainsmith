import { LayoutSideContentRight } from '@gravity-ui/icons';
import type { ReactNode } from 'react';

/** Right work area of the app shell: an inset panel beside the Thread. */
export function WorkPanel({ title, onClose, children }: { title: string; onClose?: () => void; children: ReactNode }) {
    return (
        <section
            aria-label={title}
            className="flex min-h-0 w-[380px] shrink-0 flex-col rounded-xl border bg-card dark:bg-[color-mix(in_srgb,var(--color-card)_70%,var(--color-background))]"
        >
            <header className="flex h-12 items-center gap-1 border-b px-4">
                <h2 className="flex-1 text-sm font-semibold">{title}</h2>
                {onClose && (
                    <button
                        type="button"
                        onClick={onClose}
                        aria-label={`Close ${title}`}
                        title={`Close ${title}`}
                        className="grid size-7 place-items-center rounded-md text-muted-foreground hover:bg-accent"
                    >
                        <LayoutSideContentRight className="size-4" />
                    </button>
                )}
            </header>
            <div className="min-h-0 flex-1 overflow-y-auto p-4">{children}</div>
        </section>
    );
}

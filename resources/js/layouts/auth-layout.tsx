import type { ReactNode } from 'react';

/**
 * Register and log in. On a phone the form fills the screen with its actions pinned to the bottom (D2);
 * on wider screens the same column sits in the middle of the page.
 */
export function AuthLayout({
    title,
    description,
    children,
}: {
    title: string;
    description: string;
    children: ReactNode;
}) {
    return (
        <main className="flex min-h-dvh flex-col px-5 pt-14 pb-8 sm:justify-center sm:py-12">
            <div className="mx-auto flex w-full max-w-sm flex-1 flex-col sm:flex-none">
                <div className="flex items-center gap-2 font-display text-lg font-bold tracking-tight">
                    <span className="size-2.5 rounded-full bg-plate" />
                    Gainsmith
                </div>
                <h1 className="mt-10 font-display text-3xl leading-tight font-bold tracking-tight">{title}</h1>
                <p className="mt-2.5 text-base text-muted-foreground">{description}</p>
                {children}
            </div>
        </main>
    );
}

/** The form's submit button and the link to the other auth page, pushed to the bottom of the screen on phones. */
export function AuthActions({ children }: { children: ReactNode }) {
    return (
        <>
            <div className="min-h-10 flex-1 sm:flex-none" />
            <div className="flex flex-col items-center gap-3">{children}</div>
        </>
    );
}

export function AuthSwitch({ prompt, children }: { prompt: string; children: ReactNode }) {
    return (
        <p className="flex items-center gap-0.5 text-sm text-muted-foreground">
            {prompt}
            {children}
        </p>
    );
}

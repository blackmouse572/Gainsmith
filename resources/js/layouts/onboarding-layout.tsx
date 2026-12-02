import type { ReactNode } from 'react';

/** One Onboarding step: a single column that fills a phone, with its actions pinned to the bottom. */
export function OnboardingLayout({ children }: { children: ReactNode }) {
    return (
        <main className="flex min-h-dvh flex-col px-5 pt-5 pb-8 sm:py-10">
            <div className="mx-auto flex w-full max-w-md flex-1 flex-col">{children}</div>
        </main>
    );
}

/** Pushes a step's actions to the bottom of the column. */
export function OnboardingActions({ children }: { children: ReactNode }) {
    return (
        <>
            <div className="min-h-10 flex-1" />
            <div className="flex items-center gap-3">{children}</div>
        </>
    );
}

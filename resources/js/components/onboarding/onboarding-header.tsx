import type { ReactNode } from 'react';
import { Link } from '@inertiajs/react';

import { buttonVariants } from '@/components/ui/button';
import { cn } from '@/lib/utils';

export interface OnboardingProgress {
    number: number;
    total: number;
    label: string;
    back: string | null;
}

/** Top of every Onboarding step: Back, the Stepper, then the step's title and a one-line why. */
export function OnboardingHeader({
    progress,
    back,
    title,
    subtitle,
}: {
    progress: OnboardingProgress;
    back?: string | null;
    title: string;
    subtitle: ReactNode;
}) {
    const backTo = back === undefined ? progress.back : back;

    return (
        <header className="flex flex-col gap-3">
            <div className="-ml-2.5 flex h-8 items-center">
                {backTo && (
                    <Link href={backTo} className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                        Back
                    </Link>
                )}
            </div>
            <Stepper progress={progress} />
            <h1 className="mt-3 font-display text-2xl leading-tight font-bold tracking-tight">{title}</h1>
            <p className="text-sm text-muted-foreground">{subtitle}</p>
        </header>
    );
}

function Stepper({ progress }: { progress: OnboardingProgress }) {
    return (
        <div className="flex flex-col gap-2">
            <div
                role="progressbar"
                aria-label="Onboarding"
                aria-valuemin={1}
                aria-valuemax={progress.total}
                aria-valuenow={progress.number}
                className="flex gap-1.5"
            >
                {Array.from({ length: progress.total }, (_, index) => (
                    <span
                        key={index}
                        className={cn(
                            'h-1 flex-1 rounded-full',
                            index < progress.number ? 'bg-foreground' : 'bg-border',
                        )}
                    />
                ))}
            </div>
            <span className="text-xs text-muted-foreground">
                Step {progress.number} of {progress.total} · {progress.label}
            </span>
        </div>
    );
}

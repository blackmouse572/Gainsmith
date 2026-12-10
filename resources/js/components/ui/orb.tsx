import { cn } from '@/lib/utils';

/**
 * aicss.dev's B3 "Generating" orb: three circles bloom outward in turn, drawn in currentColor. Without a label it is
 * decoration beside text that already says what is happening.
 */
export function Orb({ label, className }: { label?: string; className?: string }) {
    return (
        <span
            role={label ? 'img' : undefined}
            aria-label={label}
            aria-hidden={label ? undefined : true}
            className={cn('relative inline-block size-5 shrink-0 overflow-hidden', className)}
        >
            {[0, -1.4, -2.8].map((delay, index) => (
                <span
                    key={delay}
                    className={cn(
                        'absolute inset-0 m-auto size-1/4 rounded-full bg-current motion-safe:animate-orb-bloom',
                        index > 0 && 'motion-reduce:opacity-30 motion-reduce:blur-[1px]',
                    )}
                    style={{ animationDelay: `${delay}s` }}
                />
            ))}
        </span>
    );
}

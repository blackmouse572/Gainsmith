import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

/** The framed Card shell from D1: a muted tray holding a white surface. */
function Card({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div
            data-slot="card"
            className={cn('flex flex-col gap-1 rounded-xl border bg-muted p-1 text-card-foreground', className)}
            {...props}
        />
    );
}

function CardHeader({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div data-slot="card-header" className={cn('flex items-center gap-2 px-3 pt-2 pb-1', className)} {...props} />
    );
}

function CardKicker({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div
            data-slot="card-kicker"
            className={cn(
                'flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase before:size-1.5 before:rounded-full before:bg-current',
                className,
            )}
            {...props}
        />
    );
}

function CardContent({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div
            data-slot="card-content"
            className={cn('rounded-lg border bg-card p-4 shadow-[0_1px_2px_rgb(0_0_0/0.04)]', className)}
            {...props}
        />
    );
}

function CardTitle({ className, ...props }: ComponentProps<'h3'>) {
    return (
        <h3
            data-slot="card-title"
            className={cn('font-display text-xl leading-tight font-semibold tracking-tight', className)}
            {...props}
        />
    );
}

function CardFooter({ className, ...props }: ComponentProps<'div'>) {
    return (
        <div data-slot="card-footer" className={cn('flex items-center justify-end gap-2 p-1', className)} {...props} />
    );
}

export { Card, CardContent, CardFooter, CardHeader, CardKicker, CardTitle };

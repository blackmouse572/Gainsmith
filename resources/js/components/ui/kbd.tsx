import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

function Kbd({ className, ...props }: ComponentProps<'kbd'>) {
    return (
        <kbd
            data-slot="kbd"
            className={cn(
                'rounded-[5px] border bg-muted px-1.5 py-px font-mono text-[11px] text-muted-foreground',
                className,
            )}
            {...props}
        />
    );
}

export { Kbd };

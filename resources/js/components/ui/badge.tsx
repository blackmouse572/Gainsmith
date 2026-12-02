import { cva, type VariantProps } from 'class-variance-authority';
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

const badgeVariants = cva(
    'inline-flex h-6 shrink-0 items-center gap-1 rounded-full px-2.5 text-xs font-medium whitespace-nowrap [&_svg]:size-3 [&_svg]:shrink-0',
    {
        variants: {
            tone: {
                default: '[--tone:var(--color-foreground)]',
                accent: '[--tone:var(--color-plate)]',
                success: '[--tone:var(--color-success)]',
                warning: '[--tone:var(--color-warning)]',
                danger: '[--tone:var(--color-destructive)]',
            },
            appearance: {
                solid: 'bg-(--tone) text-background',
                soft: 'bg-secondary text-(--tone)',
                plain: 'px-0 text-(--tone)',
                tinted: 'bg-(--tone)/12 text-(--tone)',
            },
        },
        compoundVariants: [{ tone: 'accent', appearance: 'solid', className: 'text-plate-foreground' }],
        defaultVariants: {
            tone: 'default',
            appearance: 'tinted',
        },
    },
);

function Badge({ className, tone, appearance, ...props }: ComponentProps<'span'> & VariantProps<typeof badgeVariants>) {
    return <span data-slot="badge" className={cn(badgeVariants({ tone, appearance }), className)} {...props} />;
}

export { Badge, badgeVariants };

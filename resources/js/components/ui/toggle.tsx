import { Check, Plus } from '@gravity-ui/icons';
import { Toggle as TogglePrimitive } from '@base-ui/react/toggle';
import { cva, type VariantProps } from 'class-variance-authority';

import { cn } from '@/lib/utils';

const toggleChipVariants = cva(
    'group/chip inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full border font-medium whitespace-nowrap outline-none select-none transition-[background,color,box-shadow] focus-visible:ring-3 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50 [&_svg]:size-3.5 [&_svg]:shrink-0',
    {
        variants: {
            size: {
                default: 'h-8 pr-3 pl-2.5 text-sm',
                sm: 'h-7 pr-2.5 pl-2 text-xs',
            },
        },
        defaultVariants: { size: 'default' },
    },
);

/**
 * Doop "ToggleChip": a selectable pill. Off is an outlined pill with a plus that reads as tappable;
 * pressed fills with the foreground colour and shows a check. Badge stays for read-only status.
 */
function ToggleChip({
    className,
    size,
    children,
    ...props
}: TogglePrimitive.Props & VariantProps<typeof toggleChipVariants>) {
    return (
        <TogglePrimitive
            data-slot="toggle-chip"
            className={cn(
                toggleChipVariants({ size }),
                'border-input bg-linear-to-b from-card to-[color-mix(in_srgb,var(--color-card)_95%,#000)] text-foreground shadow-[inset_0_1px_0_rgb(255_255_255/0.8),0_1px_2px_rgb(0_0_0/0.06)] hover:bg-accent',
                'dark:border-border dark:from-secondary dark:to-secondary dark:shadow-[inset_0_1px_0_rgb(255_255_255/0.06)]',
                'data-pressed:border-foreground data-pressed:from-foreground data-pressed:to-foreground data-pressed:text-background data-pressed:shadow-[inset_0_1px_0_rgb(255_255_255/0.14),0_1px_2px_rgb(0_0_0/0.18)]',
                className,
            )}
            {...props}
        >
            <Plus className="text-muted-foreground group-data-pressed/chip:hidden" />
            <Check className="hidden group-data-pressed/chip:block" />
            {children}
        </TogglePrimitive>
    );
}

export { ToggleChip, toggleChipVariants };

import { Field as FieldPrimitive } from '@base-ui/react/field';
import type * as React from 'react';

import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';

type FieldProps = Omit<React.ComponentProps<typeof Input>, 'children'> & {
    label: string;
    unit?: string;
    hint?: string;
    error?: string;
};

/** Doop "Input": a labelled input with an optional unit, a hint, and an error that replaces the hint. */
function Field({ label, unit, hint, error, className, disabled, ...props }: FieldProps) {
    return (
        <FieldPrimitive.Root
            data-slot="field"
            invalid={Boolean(error)}
            disabled={disabled}
            className={cn('flex w-full flex-col gap-1.5 data-disabled:opacity-50', className)}
        >
            <FieldPrimitive.Label className="text-sm font-medium text-foreground">{label}</FieldPrimitive.Label>
            <div className="relative">
                <Input
                    aria-invalid={error ? true : undefined}
                    disabled={disabled}
                    className={cn(
                        'h-11 rounded-lg bg-card px-3 text-base md:text-base dark:bg-card',
                        'aria-invalid:ring-[3px] aria-invalid:ring-destructive/15 dark:aria-invalid:border-destructive',
                        unit && 'pr-12',
                    )}
                    {...props}
                />
                {unit && (
                    <span className="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-muted-foreground">
                        {unit}
                    </span>
                )}
            </div>
            {error ? (
                <FieldPrimitive.Error match className="text-xs text-destructive">
                    {error}
                </FieldPrimitive.Error>
            ) : (
                hint && (
                    <FieldPrimitive.Description className="text-xs text-muted-foreground">
                        {hint}
                    </FieldPrimitive.Description>
                )
            )}
        </FieldPrimitive.Root>
    );
}

export { Field };

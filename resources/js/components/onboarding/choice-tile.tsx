import { Radio } from '@base-ui/react/radio';
import { RadioGroup } from '@base-ui/react/radio-group';
import type { ComponentProps, ReactNode } from 'react';

import { cn } from '@/lib/utils';

/** A set of ChoiceTiles where exactly one is picked. */
export function ChoiceTiles<Value extends string>({
    value,
    onValueChange,
    className,
    children,
    ...props
}: Omit<ComponentProps<typeof RadioGroup>, 'value' | 'onValueChange'> & {
    value: Value;
    onValueChange: (value: Value) => void;
}) {
    return (
        <RadioGroup
            value={value}
            onValueChange={(next) => onValueChange(next as Value)}
            className={cn('flex flex-col gap-2.5', className)}
            {...props}
        >
            {children}
        </RadioGroup>
    );
}

/** Doop "ChoiceTile": an icon, a title and one line of help, with a radio mark at the end. */
export function ChoiceTile({
    value,
    icon,
    title,
    description,
}: {
    value: string;
    icon: ReactNode;
    title: string;
    description: string;
}) {
    return (
        <Radio.Root
            value={value}
            className="group flex w-full cursor-pointer items-center gap-3.5 rounded-xl border bg-card p-4 text-left outline-none transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 data-checked:border-foreground data-checked:ring-1 data-checked:ring-foreground"
        >
            <span className="flex size-10 flex-none items-center justify-center rounded-lg border bg-muted [&_svg]:size-[18px]">
                {icon}
            </span>
            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="text-sm font-semibold">{title}</span>
                <span className="text-xs text-muted-foreground">{description}</span>
            </span>
            <span className="flex size-[18px] flex-none items-center justify-center rounded-full border-[1.5px] border-muted-foreground/50 group-data-checked:border-foreground">
                <Radio.Indicator className="size-2 rounded-full bg-foreground" />
            </span>
        </Radio.Root>
    );
}

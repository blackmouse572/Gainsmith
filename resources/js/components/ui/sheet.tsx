import { Dialog as SheetPrimitive } from '@base-ui/react/dialog';
import type { ComponentProps } from 'react';

import { cn } from '@/lib/utils';

function Sheet(props: SheetPrimitive.Root.Props) {
    return <SheetPrimitive.Root data-slot="sheet" {...props} />;
}

function SheetTrigger(props: SheetPrimitive.Trigger.Props) {
    return <SheetPrimitive.Trigger data-slot="sheet-trigger" {...props} />;
}

function SheetClose(props: SheetPrimitive.Close.Props) {
    return <SheetPrimitive.Close data-slot="sheet-close" {...props} />;
}

function SheetContent({
    className,
    side = 'left',
    children,
    ...props
}: SheetPrimitive.Popup.Props & { side?: 'left' | 'right' }) {
    return (
        <SheetPrimitive.Portal>
            <SheetPrimitive.Backdrop
                data-slot="sheet-overlay"
                className="fixed inset-0 z-50 bg-black/40 transition-opacity duration-200 data-[ending-style]:opacity-0 data-[starting-style]:opacity-0"
            />
            <SheetPrimitive.Popup
                data-slot="sheet-content"
                className={cn(
                    'fixed inset-y-0 z-50 flex w-[300px] max-w-[85vw] flex-col bg-background shadow-xl outline-none transition-transform duration-250 ease-out',
                    side === 'left'
                        ? 'left-0 rounded-r-xl data-[ending-style]:-translate-x-full data-[starting-style]:-translate-x-full'
                        : 'right-0 rounded-l-xl data-[ending-style]:translate-x-full data-[starting-style]:translate-x-full',
                    className,
                )}
                {...props}
            >
                {children}
            </SheetPrimitive.Popup>
        </SheetPrimitive.Portal>
    );
}

function SheetTitle({ className, ...props }: SheetPrimitive.Title.Props) {
    return (
        <SheetPrimitive.Title
            data-slot="sheet-title"
            className={cn('font-display font-semibold', className)}
            {...props}
        />
    );
}

function SheetDescription({ className, ...props }: ComponentProps<typeof SheetPrimitive.Description>) {
    return (
        <SheetPrimitive.Description
            data-slot="sheet-description"
            className={cn('text-sm text-muted-foreground', className)}
            {...props}
        />
    );
}

export { Sheet, SheetClose, SheetContent, SheetDescription, SheetTitle, SheetTrigger };

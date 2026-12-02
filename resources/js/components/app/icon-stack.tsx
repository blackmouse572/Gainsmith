import { BrandMark } from '@/components/app/brand-mark';
import { cn } from '@/lib/utils';

/** Empty-state illustration: the mark on a front tile with two lighter tiles stacked behind it. */
export function IconStack({ size = 'default', className }: { size?: 'default' | 'sm'; className?: string }) {
    const tile =
        'absolute bottom-0 left-1/2 size-(--w) rounded-[calc(var(--w)*0.28)] border border-[color-mix(in_srgb,var(--color-plate)_30%,var(--color-border))] bg-card';

    return (
        <span
            aria-hidden
            className={cn(
                'relative inline-block h-[calc(var(--w)*1.42)] w-[calc(var(--w)+8px)] shrink-0',
                size === 'sm' ? '[--w:44px]' : '[--w:64px]',
                className,
            )}
        >
            <i className={cn(tile, '-translate-x-1/2 translate-y-[calc(var(--w)*-0.4)] scale-70 opacity-50')} />
            <i className={cn(tile, '-translate-x-1/2 translate-y-[calc(var(--w)*-0.2)] scale-85 opacity-80')} />
            <span
                className={cn(
                    tile,
                    'grid -translate-x-1/2 place-items-center bg-linear-to-b from-card to-muted shadow-[inset_0_1px_0_rgb(255_255_255/0.7),0_1px_2px_rgb(0_0_0/0.08),0_8px_18px_-8px_rgb(0_0_0/0.22)] dark:shadow-[inset_0_1px_0_rgb(255_255_255/0.06),0_1px_2px_rgb(0_0_0/0.5)]',
                )}
            >
                <BrandMark className="size-[calc(var(--w)*0.56)]" />
            </span>
        </span>
    );
}

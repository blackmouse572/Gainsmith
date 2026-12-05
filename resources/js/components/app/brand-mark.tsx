import markDark from '../../../images/gainsmith-mark-small-dark.svg';
import mark from '../../../images/gainsmith-mark-small.svg';

import { useAppearance } from '@/lib/appearance';
import { cn } from '@/lib/utils';

/** The Plate Hammer mark without sparks, for 40px and below. */
export function BrandMark({ className }: { className?: string }) {
    const appearance = useAppearance();

    return (
        <picture className={cn('block size-7 shrink-0', className)}>
            {appearance === 'system' && <source srcSet={markDark} media="(prefers-color-scheme: dark)" />}
            <img src={appearance === 'dark' ? markDark : mark} alt="" className="size-full" />
        </picture>
    );
}

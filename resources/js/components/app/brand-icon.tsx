import type { SimpleIcon } from 'simple-icons';

/**
 * A third-party brand logo from Simple Icons. It draws in currentColor so the
 * theme tokens colour it; Gravity UI stays the set for interface icons.
 */
export function BrandIcon({ icon, className }: { icon: SimpleIcon; className?: string }) {
    return (
        <svg role="img" viewBox="0 0 24 24" fill="currentColor" aria-label={icon.title} className={className}>
            <path d={icon.path} />
        </svg>
    );
}

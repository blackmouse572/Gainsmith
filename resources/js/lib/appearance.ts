import { usePage } from '@inertiajs/react';

export type Appearance = 'system' | 'light' | 'dark';

/** The Member's Appearance from Settings; signed out, the device decides. */
export function useAppearance(): Appearance {
    const { member } = usePage<{ member?: { appearance?: Appearance } | null }>().props;

    return member?.appearance ?? 'system';
}

/** Keeps data-theme on <html> in step with Settings; "system" removes it so prefers-color-scheme decides. */
export function applyAppearance(appearance: Appearance | undefined) {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;

    if (!appearance || appearance === 'system') {
        delete root.dataset.theme;
    } else {
        root.dataset.theme = appearance;
    }
}

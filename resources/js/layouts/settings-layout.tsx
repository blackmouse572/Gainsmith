import { Link, usePage } from '@inertiajs/react';
import { Bell, ChevronLeft, Magnifier, PlugConnection, Person, Sliders, Smartphone } from '@gravity-ui/icons';
import { type ComponentType, type ReactNode, useEffect, useRef, useState } from 'react';

import { Kbd } from '@/components/ui/kbd';
import { AppLayout } from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

export type SettingsSection = {
    title: string;
    href: string;
    icon: ComponentType<{ className?: string }>;
    description: string;
    /** What "Search settings" matches besides the title. */
    keywords: string;
};

export const settingsSections: { group: string; items: SettingsSection[] }[] = [
    {
        group: 'You',
        items: [
            {
                title: 'Preferences',
                href: '/settings/preferences',
                icon: Sliders,
                description: 'Units, appearance, coaching style',
                keywords:
                    'units kg lb stone language english vietnamese appearance dark light theme week monday sunday photos ask unsure suggest remember memories training plan instructions coaching style about',
            },
            {
                title: 'Targets and check-ins',
                href: '/settings/targets',
                icon: Bell,
                description: 'Daily Target and when the coach reaches out',
                keywords:
                    'daily target calories protein kcal weekly review check-ins weigh-in reminder lunch evening pace time zone quiet hours',
            },
        ],
    },
    {
        group: 'Coach',
        items: [
            {
                title: 'AI providers',
                href: '/settings/ai',
                icon: PlugConnection,
                description: 'Your key, models and usage',
                keywords: 'ai key openrouter deepseek models jev usage cost',
            },
            {
                title: 'iPhone Shortcut',
                href: '/settings/shortcut',
                icon: Smartphone,
                description: 'Log by voice or photo without opening the app',
                keywords: 'iphone ios shortcut siri voice dictate photo camera action button back tap key log quick',
            },
        ],
    },
    {
        group: 'Account',
        items: [
            {
                title: 'Account and data',
                href: '/settings/account',
                icon: Person,
                description: 'Sign-in, devices, export, delete',
                keywords: 'account name email password sign out devices sessions export download photos delete',
            },
        ],
    },
];

/** The sections whose title or keywords hold every word of the query. */
export function matchingSections(query: string) {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);

    return settingsSections
        .map((section) => ({
            ...section,
            items: section.items.filter((item) => {
                const haystack = `${item.title} ${item.description} ${item.keywords}`.toLowerCase();
                return words.every((word) => haystack.includes(word));
            }),
        }))
        .filter((section) => section.items.length > 0);
}

/** "Search settings": filters the section list; "/" focuses it. */
export function SettingsSearch({ value, onChange }: { value: string; onChange: (value: string) => void }) {
    const input = useRef<HTMLInputElement>(null);

    useEffect(() => {
        const focus = (event: KeyboardEvent) => {
            const typing = event.target instanceof HTMLElement && event.target.closest('input, textarea, select');
            if (event.key === '/' && !typing) {
                event.preventDefault();
                input.current?.focus();
            }
        };
        window.addEventListener('keydown', focus);
        return () => window.removeEventListener('keydown', focus);
    }, []);

    return (
        <label className="flex h-9 items-center gap-2 rounded-lg border bg-card px-2.5 text-sm text-muted-foreground focus-within:border-ring has-[input:not(:placeholder-shown)]:text-foreground">
            <Magnifier className="size-4 shrink-0" />
            <input
                ref={input}
                type="search"
                value={value}
                onChange={(event) => onChange(event.target.value)}
                placeholder="Search settings"
                aria-label="Search settings"
                className="min-w-0 flex-1 bg-transparent text-foreground outline-none placeholder:text-muted-foreground"
            />
            <Kbd className="max-md:hidden">/</Kbd>
        </label>
    );
}

/** Settings: a section list beside the open section, after the sectioned Settings design. On a phone the list is
 * its own page (/settings) and a section opens full width with a way back. */
export function SettingsLayout({
    title,
    description,
    children,
}: {
    title: string;
    description: string;
    children: ReactNode;
}) {
    const { url } = usePage();
    const [query, setQuery] = useState('');
    const sections = matchingSections(query);

    return (
        <AppLayout title="Settings" subtitle={title}>
            <div className="flex min-h-0 flex-1">
                <nav className="hidden w-60 flex-none flex-col gap-1 border-r p-3 md:flex" aria-label="Settings">
                    <SettingsSearch value={query} onChange={setQuery} />
                    {sections.length === 0 && (
                        <p className="px-2.5 pt-3 text-xs text-muted-foreground">No settings match “{query}”.</p>
                    )}
                    {sections.map((section) => (
                        <div key={section.group} className="flex flex-col gap-0.5 pt-2">
                            <span className="px-2.5 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                                {section.group}
                            </span>
                            {section.items.map((item) => (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={url.startsWith(item.href) ? 'page' : undefined}
                                    className={cn(
                                        'flex h-9 items-center gap-2.5 rounded-lg px-2.5 text-sm text-muted-foreground hover:bg-accent [&_svg]:size-4',
                                        'aria-[current=page]:border aria-[current=page]:bg-background aria-[current=page]:font-medium aria-[current=page]:text-foreground',
                                    )}
                                >
                                    <item.icon />
                                    {item.title}
                                </Link>
                            ))}
                        </div>
                    ))}
                </nav>
                <div className="min-w-0 flex-1 overflow-y-auto">
                    <div className="mx-auto flex max-w-3xl flex-col gap-10 px-5 py-6 md:py-8 lg:px-10 lg:py-12">
                        <header className="flex flex-col gap-1.5">
                            <Link
                                href="/settings"
                                className="-ml-1 mb-2 inline-flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground md:hidden"
                            >
                                <ChevronLeft className="size-4" />
                                Settings
                            </Link>
                            <h2 className="font-display text-3xl font-semibold tracking-tight">{title}</h2>
                            <p className="text-sm text-muted-foreground">{description}</p>
                        </header>
                        {children}
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}

/** One titled block of a Settings section. */
export function SettingsGroup({
    title,
    description,
    action,
    children,
}: {
    title: string;
    description: string;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section className="flex flex-col gap-3">
            <div className="flex items-end justify-between gap-4">
                <div className="flex flex-col gap-0.5">
                    <h3 className="text-base font-semibold">{title}</h3>
                    <p className="text-xs text-muted-foreground">{description}</p>
                </div>
                {action}
            </div>
            {children}
        </section>
    );
}

/** The framed block a Settings section's rows sit in. */
export function SettingsRows({ children }: { children: ReactNode }) {
    return <div className="divide-y overflow-hidden rounded-2xl border bg-card">{children}</div>;
}

/**
 * A SettingsRow: what it is on the left, its controls on the right. `stacked` puts the controls under the label,
 * as narrow screens do for segmented controls and selects.
 */
export function SettingsRow({
    title,
    description,
    stacked = false,
    children,
}: {
    title: string;
    description: string;
    stacked?: boolean;
    children: ReactNode;
}) {
    return (
        <div
            className={cn(
                'flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-4 py-3.5',
                stacked && 'max-sm:flex-col max-sm:items-stretch',
            )}
        >
            <div className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5 max-sm:basis-auto">
                <span className="text-sm font-medium">{title}</span>
                <span className="text-xs text-muted-foreground">{description}</span>
            </div>
            <div className="flex items-center gap-3">{children}</div>
        </div>
    );
}

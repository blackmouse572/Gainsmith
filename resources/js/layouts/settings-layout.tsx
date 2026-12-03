import { Link, usePage } from '@inertiajs/react';
import { Bell, PlugConnection, Person } from '@gravity-ui/icons';
import type { ReactNode } from 'react';

import { AppLayout } from '@/layouts/app-layout';
import { cn } from '@/lib/utils';

// A later ticket adds Preferences.
const sections = [
    { group: 'You', items: [{ title: 'Targets and check-ins', href: '/settings/targets', icon: Bell }] },
    { group: 'Coach', items: [{ title: 'AI providers', href: '/settings/ai', icon: PlugConnection }] },
    { group: 'Account', items: [{ title: 'Account and data', href: '/settings/account', icon: Person }] },
];

/** Settings: a section list beside the open section, after the sectioned Settings design. */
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

    return (
        <AppLayout title="Settings" subtitle={title}>
            <div className="flex min-h-0 flex-1">
                <nav className="hidden w-56 flex-none flex-col gap-1 border-r p-3 md:flex" aria-label="Settings">
                    {sections.map((section) => (
                        <div key={section.group} className="flex flex-col gap-0.5">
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
                    <div className="mx-auto flex max-w-3xl flex-col gap-10 px-5 py-8 lg:px-10 lg:py-12">
                        <header className="flex flex-col gap-1.5">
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
    children,
}: {
    title: string;
    description: string;
    children: ReactNode;
}) {
    return (
        <section className="flex flex-col gap-3">
            <div className="flex flex-col gap-0.5">
                <h3 className="text-base font-semibold">{title}</h3>
                <p className="text-xs text-muted-foreground">{description}</p>
            </div>
            {children}
        </section>
    );
}

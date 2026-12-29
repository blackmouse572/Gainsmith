import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { AppLayout } from '@/layouts/app-layout';
import { matchingSections, SettingsSearch } from '@/layouts/settings-layout';
import type { Appearance } from '@/lib/appearance';
import type { Units } from '@/lib/units';

type Member = { name: string; units: Units; appearance: Appearance };

const unitLabels: Record<Units, string> = { metric: 'kg', imperial: 'lb', stone: 'st' };
const appearanceLabels: Record<Appearance, string> = { system: 'System', light: 'Light', dark: 'Dark' };

/** Settings on a phone: every section with what it holds now. Wider screens open Preferences beside the list. */
export default function SettingsIndex({
    provider,
    calories,
    has_shortcut,
}: {
    provider: string | null;
    calories: number | null;
    has_shortcut: boolean;
}) {
    const { member } = usePage<{ member: Member }>().props;
    const [query, setQuery] = useState('');
    const sections = matchingSections(query);

    useEffect(() => {
        if (window.matchMedia('(min-width: 768px)').matches) {
            // router.replace only swaps the URL on the client and would leave this phone-only list (hidden on md+)
            // as a blank page, so fetch Preferences from the server.
            router.visit('/settings/preferences', { replace: true });
        }
    }, []);

    const summaries: Record<string, string | null> = {
        '/settings/preferences': `${unitLabels[member.units]} · ${appearanceLabels[member.appearance]}`,
        '/settings/targets': calories === null ? null : `${calories.toLocaleString('en')} kcal`,
        '/settings/ai': provider,
        '/settings/shortcut': has_shortcut ? 'On' : null,
        '/settings/account': member.name.split(' ')[0] ?? null,
    };

    return (
        <AppLayout title="Settings">
            <div className="flex min-h-0 flex-1 flex-col overflow-y-auto md:hidden">
                <div className="flex flex-col gap-6 px-4 py-6">
                    <header className="flex flex-col gap-1.5">
                        <h2 className="font-display text-3xl font-semibold tracking-tight">Settings</h2>
                        <p className="text-sm text-muted-foreground">Your preferences, targets and AI connection.</p>
                    </header>
                    <SettingsSearch value={query} onChange={setQuery} />
                    {sections.length === 0 && (
                        <p className="text-sm text-muted-foreground">No settings match “{query}”.</p>
                    )}
                    {sections.map((section) => (
                        <section key={section.group} className="flex flex-col gap-2">
                            <h3 className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                                {section.group}
                            </h3>
                            <div className="divide-y overflow-hidden rounded-2xl border bg-card">
                                {section.items.map((item) => (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        className="flex items-center justify-between gap-4 px-4 py-3.5 hover:bg-accent"
                                    >
                                        <span className="flex min-w-0 flex-col gap-0.5">
                                            <span className="text-sm font-medium">{item.title}</span>
                                            <span className="text-xs text-muted-foreground">{item.description}</span>
                                        </span>
                                        {summaries[item.href] && (
                                            <Badge appearance="soft" className="shrink-0">
                                                {summaries[item.href]}
                                            </Badge>
                                        )}
                                    </Link>
                                ))}
                            </div>
                        </section>
                    ))}
                </div>
            </div>
        </AppLayout>
    );
}

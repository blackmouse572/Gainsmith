import { Form, router, usePage } from '@inertiajs/react';
import { Pencil, Plus, TrashBin } from '@gravity-ui/icons';
import { useState } from 'react';

import { DataNotice } from '@/components/ai/data-notice';
import { JevKey } from '@/components/ai/jev-key';
import { KeyForm } from '@/components/ai/key-form';
import { ModelChoices } from '@/components/ai/model-choices';
import { ProviderCard } from '@/components/ai/provider-card';
import { type ConnectionPage, type MonthOfUsage, type Provider, providers } from '@/components/ai/types';
import { UsageSummary } from '@/components/ai/usage-summary';
import { Button } from '@/components/ui/button';
import { SettingsGroup, SettingsLayout } from '@/layouts/settings-layout';
import { formatCheckedAt } from '@/lib/format';

export default function AiProviders({ ai, usage }: { ai: ConnectionPage; usage: MonthOfUsage | null }) {
    const connection = ai.connection;
    // A provider whose key form is open: a replacement key, or a switch to the other provider.
    const [editing, setEditing] = useState<Provider | null>(null);
    const [checking, setChecking] = useState(false);
    const errors = usePage().props.errors as { api_key?: string };

    const check = () =>
        router.post(
            '/ai/check',
            {},
            {
                preserveScroll: true,
                onStart: () => setChecking(true),
                onFinish: () => setChecking(false),
            },
        );

    return (
        <SettingsLayout
            title="AI providers"
            description="Gainsmith runs on your own key. Pick a provider, then the models it uses."
        >
            <SettingsGroup
                title="Providers"
                description="Connect one. You can switch any time; your Memories and logs stay."
            >
                <div className="flex flex-col gap-2.5">
                    {(Object.keys(providers) as Provider[]).map((provider) =>
                        provider === connection?.provider ? (
                            <ProviderCard
                                key={provider}
                                provider={provider}
                                connected
                                meta={`Your own key${connection.checked_at ? `. Last checked ${formatCheckedAt(connection.checked_at)}` : ''}.`}
                            />
                        ) : (
                            <ProviderCard
                                key={provider}
                                provider={provider}
                                meta={providers[provider].pitch}
                                action={
                                    <Button
                                        size="sm"
                                        onClick={() => setEditing(provider)}
                                        aria-label={`Connect ${providers[provider].name}`}
                                    >
                                        <Plus /> Connect
                                    </Button>
                                }
                            />
                        ),
                    )}
                </div>
            </SettingsGroup>

            {editing && (
                <SettingsGroup
                    title={`${providers[editing].name} key`}
                    description={`Make one at ${providers[editing].keysLabel}. We test it before saving${connection && connection.provider !== editing ? `, then switch you from ${providers[connection.provider].name}` : ''}.`}
                >
                    <KeyForm
                        key={editing}
                        provider={editing}
                        submitLabel="Test and save"
                        onSaved={() => setEditing(null)}
                        className="flex flex-col gap-4 rounded-xl border bg-card p-4"
                        actions={(button) => (
                            <div className="flex gap-2 [&>button]:w-auto">
                                {button}
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="lg"
                                    className="w-auto"
                                    onClick={() => setEditing(null)}
                                >
                                    Cancel
                                </Button>
                            </div>
                        )}
                    />
                </SettingsGroup>
            )}

            {connection && !editing && (
                <>
                    <SettingsGroup
                        title={`${providers[connection.provider].name} key`}
                        description="Stored encrypted. We never show it again after you save it."
                    >
                        <div className="flex flex-col gap-3 rounded-xl border bg-card p-4">
                            <span className="text-sm font-medium">API key</span>
                            <div className="flex h-11 items-center rounded-lg border bg-background px-3 font-mono text-sm tracking-wide">
                                <span aria-label={`Key ending ${connection.key_last4}`}>
                                    ••••••••••••••••{connection.key_last4}
                                </span>
                            </div>
                            {errors.api_key ? (
                                <span className="text-xs text-destructive">{errors.api_key}</span>
                            ) : (
                                <span className="text-xs text-muted-foreground">
                                    {connection.checked_at
                                        ? `Working · checked ${formatCheckedAt(connection.checked_at)}`
                                        : 'Not checked yet'}
                                </span>
                            )}
                            <div className="flex flex-wrap items-center gap-2">
                                <Button variant="outline" size="sm" disabled={checking} onClick={check}>
                                    {checking ? 'Testing…' : 'Test connection'}
                                </Button>
                                <Button variant="outline" size="sm" onClick={() => setEditing(connection.provider)}>
                                    <Pencil /> Replace key
                                </Button>
                                <RemoveKey />
                            </div>
                        </div>
                    </SettingsGroup>

                    <SettingsGroup
                        title="Models"
                        description="Two models handle each message. Only models your provider lists are offered."
                    >
                        <ModelChoices ai={ai} connection={connection} />
                        <div className="rounded-lg bg-muted px-4 py-3 text-xs text-muted-foreground">
                            <span className="font-medium text-foreground">
                                Pick something cheap and fast for decisions.
                            </span>{' '}
                            It runs on every message, so it makes up most of the cost.
                        </div>
                    </SettingsGroup>

                    {connection.provider === 'deep_seek' && (
                        <SettingsGroup
                            title="Jev decisions (optional)"
                            description="Add an OpenRouter key and Jev, a small decision model, works out what each message is. DeepSeek keeps writing the replies."
                        >
                            <JevKey connection={connection} />
                        </SettingsGroup>
                    )}

                    {usage && (
                        <SettingsGroup
                            title="Usage"
                            description={`An estimate of what your key has spent through Gainsmith. You pay ${providers[connection.provider].name} directly.`}
                        >
                            <UsageSummary usage={usage} />
                        </SettingsGroup>
                    )}

                    <DataNotice provider={connection.provider} />
                </>
            )}
        </SettingsLayout>
    );
}

/** Removing the key locks the app until a new one is saved, so it asks first. */
function RemoveKey() {
    const [confirming, setConfirming] = useState(false);

    if (!confirming) {
        return (
            <Button type="button" variant="ghost" size="sm" onClick={() => setConfirming(true)}>
                <TrashBin /> Remove key
            </Button>
        );
    }

    return (
        <Form action="/ai/key" method="delete" className="flex items-center gap-2">
            <span className="text-xs text-muted-foreground">The Thread stops until you add a key again.</span>
            <Button type="submit" variant="destructive" size="sm">
                Remove
            </Button>
            <Button type="button" variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                Keep
            </Button>
        </Form>
    );
}

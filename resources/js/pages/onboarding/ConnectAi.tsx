import { Link } from '@inertiajs/react';
import { Plus } from '@gravity-ui/icons';
import { useState } from 'react';

import { DataNotice } from '@/components/ai/data-notice';
import { KeyForm } from '@/components/ai/key-form';
import { ModelChoices } from '@/components/ai/model-choices';
import { ProviderCard } from '@/components/ai/provider-card';
import { type ConnectionPage, type Provider, providers } from '@/components/ai/types';
import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { Button, buttonVariants } from '@/components/ui/button';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';
import { formatCheckedAt } from '@/lib/format';

type Props = { progress: OnboardingProgress; ai: ConnectionPage };

export default function ConnectAi({ progress, ai }: Props) {
    const connection = ai.connection;
    // Which provider's key form is open. Without a saved key, the Member starts by picking a provider.
    const [editing, setEditing] = useState<Provider | null>(null);

    if (editing || !connection) {
        return editing ? (
            <PasteKey
                progress={progress}
                provider={editing}
                onChange={() => setEditing(null)}
                onSaved={() => setEditing(null)}
            />
        ) : (
            <ChooseProvider progress={progress} onPick={setEditing} />
        );
    }

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Pick your models"
                subtitle="A cheap, fast model decides what each message is. Your main model writes the replies."
            />

            <div className="mt-6 flex flex-1 flex-col gap-3">
                <ProviderCard
                    provider={connection.provider}
                    connected
                    meta={`Key ending ${connection.key_last4}${connection.checked_at ? ` · tested ${formatCheckedAt(connection.checked_at)}` : ''}`}
                    action={
                        <Button variant="outline" size="sm" onClick={() => setEditing(connection.provider)}>
                            Manage
                        </Button>
                    }
                />
                <ModelChoices ai={ai} connection={connection} />
                <DataNotice provider={connection.provider} />

                <OnboardingActions>
                    {connection.decision_model && connection.main_model ? (
                        <Link
                            href="/onboarding/training-plan"
                            className={buttonVariants({ size: 'lg' })}
                            data-slot="button"
                            data-variant="default"
                        >
                            Continue
                        </Link>
                    ) : (
                        <Button size="lg" disabled>
                            Pick both models to continue
                        </Button>
                    )}
                </OnboardingActions>
            </div>
        </OnboardingLayout>
    );
}

function ChooseProvider({ progress, onPick }: { progress: OnboardingProgress; onPick: (provider: Provider) => void }) {
    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Connect your AI"
                subtitle="Gainsmith runs on your own AI key. You pick the models and pay the provider directly, usually a few dollars a month."
            />

            <div className="mt-6 flex flex-col gap-2.5">
                {(Object.keys(providers) as Provider[]).map((provider) => (
                    <ProviderCard
                        key={provider}
                        provider={provider}
                        meta={providers[provider].pitch}
                        action={
                            <Button
                                size="sm"
                                onClick={() => onPick(provider)}
                                aria-label={`Connect ${providers[provider].name}`}
                            >
                                <Plus /> Connect
                            </Button>
                        }
                    />
                ))}
                <p className="mt-2 text-xs text-muted-foreground">
                    No key yet? Making one takes about two minutes. We'll link you to the right page after you pick.
                </p>
            </div>
        </OnboardingLayout>
    );
}

function PasteKey({
    progress,
    provider,
    onChange,
    onSaved,
}: {
    progress: OnboardingProgress;
    provider: Provider;
    onChange: () => void;
    onSaved: () => void;
}) {
    const { name, keysUrl, keysLabel, pitch } = providers[provider];

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title={`Paste your ${name} key`}
                subtitle={
                    <>
                        Make one at{' '}
                        <a href={keysUrl} target="_blank" rel="noreferrer" className="underline underline-offset-2">
                            {keysLabel}
                        </a>
                        , then paste it here. We test it before saving.
                    </>
                }
            />

            <KeyForm
                provider={provider}
                onSaved={onSaved}
                className="mt-6 flex flex-1 flex-col"
                actions={(button) => <OnboardingActions>{button}</OnboardingActions>}
            >
                <ProviderCard
                    provider={provider}
                    compact
                    meta={pitch.split('.')[0]}
                    action={
                        <Button type="button" variant="secondary" size="sm" onClick={onChange}>
                            Change
                        </Button>
                    }
                />
            </KeyForm>
        </OnboardingLayout>
    );
}

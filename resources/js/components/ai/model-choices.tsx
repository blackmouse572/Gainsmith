import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { ModelPicker, modelMeta } from './model-picker';
import { type ConnectionPage, type ConnectionSummary, providers } from './types';

type Role = 'decision_model' | 'main_model';

const roles: Record<Role, { title: string; meta: string }> = {
    decision_model: { title: 'Decision model', meta: 'Decides what each message is before the main model replies.' },
    main_model: { title: 'Main model', meta: 'Writes replies and reads your meal photos.' },
};

/** The decision and main model rows. Picking one saves it straight away. */
export function ModelChoices({ ai, connection }: { ai: ConnectionPage; connection: ConnectionSummary }) {
    const [picking, setPicking] = useState<Role | null>(null);
    const errors = usePage().props.errors as Partial<Record<Role, string>>;
    const providerName = providers[connection.provider].name;

    // Jev runs on the extra OpenRouter key, so it isn't in DeepSeek's list and can't be swapped here.
    const jevDecides = (role: Role) => role === 'decision_model' && connection.jev_key_last4 !== null;

    const describe = (role: Role) => {
        if (jevDecides(role)) return 'Jev · on your OpenRouter key';
        const id = connection[role];
        const model = ai.models.find((candidate) => candidate.id === id);
        if (!model) return id ?? 'Not picked yet';

        return [model.name, modelMeta(model)].filter(Boolean).join(' · ');
    };

    const choose = (role: Role, id: string) => {
        setPicking(null);
        router.put(
            '/ai/models',
            {
                decision_model: connection.decision_model ?? '',
                main_model: connection.main_model ?? '',
                [role]: id,
            },
            { preserveScroll: true },
        );
    };

    return (
        <>
            <div className="flex flex-col overflow-hidden rounded-xl border bg-card">
                {(Object.keys(roles) as Role[]).map((role) => (
                    <div
                        key={role}
                        className="flex items-center justify-between gap-3 border-b px-4 py-3.5 last:border-b-0"
                    >
                        <div className="flex min-w-0 flex-col gap-0.5">
                            <span className="text-sm font-medium">{roles[role].title}</span>
                            <span className="text-xs text-muted-foreground">{describe(role)}</span>
                            {errors[role] && <span className="text-xs text-destructive">{errors[role]}</span>}
                        </div>
                        {!jevDecides(role) && (
                            <Button
                                variant="secondary"
                                size="sm"
                                disabled={ai.models.length === 0}
                                onClick={() => setPicking(role)}
                                aria-label={`Change ${roles[role].title.toLowerCase()}`}
                            >
                                Change
                            </Button>
                        )}
                    </div>
                ))}
            </div>
            {ai.catalogue_error && <p className="text-xs text-destructive">{ai.catalogue_error}</p>}

            <ModelPicker
                title={picking ? roles[picking].title : ''}
                models={ai.models}
                selected={picking ? connection[picking] : null}
                mainOnly={picking === 'main_model'}
                providerName={providerName}
                open={picking !== null}
                onOpenChange={(open) => !open && setPicking(null)}
                onSelect={(id) => picking && choose(picking, id)}
            />
        </>
    );
}

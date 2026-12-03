import { Form } from '@inertiajs/react';
import { Plus, TrashBin } from '@gravity-ui/icons';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';

import { type ConnectionSummary, providers } from './types';

/**
 * A DeepSeek Member's optional OpenRouter key, used only for Jev decisions (ADR 0001).
 * DeepSeek stays the main model either way.
 */
export function JevKey({ connection }: { connection: ConnectionSummary }) {
    const [adding, setAdding] = useState(false);

    if (connection.jev_key_last4) {
        return (
            <div className="flex flex-col gap-3 rounded-xl border bg-card p-4">
                <span className="text-sm font-medium">OpenRouter key</span>
                <div className="flex h-11 items-center rounded-lg border bg-background px-3 font-mono text-sm tracking-wide">
                    <span aria-label={`OpenRouter key ending ${connection.jev_key_last4}`}>
                        ••••••••••••••••{connection.jev_key_last4}
                    </span>
                </div>
                <span className="text-xs text-muted-foreground">
                    Jev decides what each message is. Your main model still runs on DeepSeek.
                </span>
                <Form action="/ai/jev-key" method="delete" options={{ preserveScroll: true }}>
                    <Button type="submit" variant="ghost" size="sm">
                        <TrashBin /> Remove OpenRouter key
                    </Button>
                </Form>
            </div>
        );
    }

    if (!adding) {
        return (
            <div className="flex items-center justify-between gap-3 rounded-xl border bg-card p-4">
                <span className="text-xs text-muted-foreground">
                    Without it, your DeepSeek main model decides too. That works, but costs a little more per message.
                </span>
                <Button size="sm" onClick={() => setAdding(true)}>
                    <Plus /> Add key
                </Button>
            </div>
        );
    }

    return (
        <Form
            action="/ai/jev-key"
            method="put"
            noValidate
            resetOnSuccess
            onSuccess={() => setAdding(false)}
            options={{ preserveScroll: true }}
            className="flex flex-col gap-4 rounded-xl border bg-card p-4"
        >
            {({ errors, processing }) => (
                <>
                    <Field
                        label="OpenRouter key"
                        name="jev_key"
                        type="password"
                        autoComplete="off"
                        spellCheck={false}
                        autoFocus
                        disabled={processing}
                        hint={`Make one at ${providers.open_router.keysLabel}. Used only for Jev decisions.`}
                        error={errors.jev_key}
                    />
                    <div className="flex gap-2">
                        <Button type="submit" size="lg" className="w-auto" disabled={processing}>
                            {processing ? 'Testing…' : 'Test and save'}
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="lg"
                            className="w-auto"
                            onClick={() => setAdding(false)}
                        >
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

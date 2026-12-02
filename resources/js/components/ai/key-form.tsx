import { Form } from '@inertiajs/react';
import { CircleExclamation, Clock } from '@gravity-ui/icons';
import type { ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';

import { type Provider, providers } from './types';

/** Paste a key; the server tests it with the provider before anything is saved. */
export function KeyForm({
    provider,
    submitLabel = 'Test connection',
    actions,
    className,
    children,
    onSaved,
}: {
    provider: Provider;
    submitLabel?: string;
    actions?: (button: ReactNode) => ReactNode;
    className?: string;
    children?: ReactNode;
    onSaved?: () => void;
}) {
    const name = providers[provider].name;

    return (
        <Form
            action="/ai/key"
            method="put"
            noValidate
            resetOnSuccess
            onSuccess={() => onSaved?.()}
            options={{ preserveScroll: true }}
            className={className}
        >
            {({ errors, processing }) => {
                const button = (
                    <Button
                        type="submit"
                        size="lg"
                        variant={processing ? 'secondary' : 'default'}
                        disabled={processing}
                    >
                        {processing ? 'Testing…' : errors.api_key ? 'Test again' : submitLabel}
                    </Button>
                );

                return (
                    <>
                        <div className="flex flex-col gap-3">
                            {children}
                            <input type="hidden" name="provider" value={provider} />
                            <Field
                                label="API key"
                                name="api_key"
                                type="password"
                                autoComplete="off"
                                spellCheck={false}
                                autoFocus
                                disabled={processing}
                                hint="Stored encrypted. Once saved, we only ever show the last 4 characters."
                                error={errors.api_key ?? errors.provider}
                            />
                            {processing && (
                                <Badge appearance="soft" className="w-fit">
                                    <Clock /> Sending a test request to {name}…
                                </Badge>
                            )}
                            {!processing && errors.api_key && (
                                <Badge tone="danger" className="w-fit">
                                    <CircleExclamation /> Test failed · nothing was saved
                                </Badge>
                            )}
                        </div>
                        {actions ? actions(button) : button}
                    </>
                );
            }}
        </Form>
    );
}

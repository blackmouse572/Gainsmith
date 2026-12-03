import { Form, usePage } from '@inertiajs/react';
import { TrashBin } from '@gravity-ui/icons';
import { useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { SettingsGroup, SettingsLayout } from '@/layouts/settings-layout';

interface Member {
    name: string;
    email: string;
}

export default function Account() {
    const member = usePage<{ member: Member }>().props.member;

    return (
        <SettingsLayout title="Account and data" description="Who you are signed in as, and what happens to your data.">
            <SettingsGroup title="Account" description="Used to sign in. Your coach calls you by your first name.">
                <dl className="grid gap-4 rounded-xl border bg-card p-4 sm:grid-cols-2">
                    <div className="flex flex-col gap-1">
                        <dt className="text-xs text-muted-foreground">Name</dt>
                        <dd className="text-sm font-medium">{member.name}</dd>
                    </div>
                    <div className="flex min-w-0 flex-col gap-1">
                        <dt className="text-xs text-muted-foreground">Email</dt>
                        <dd className="truncate text-sm font-medium">{member.email}</dd>
                    </div>
                </dl>
            </SettingsGroup>

            <DeleteAccount />
        </SettingsLayout>
    );
}

/** Deleting can't be undone, so the Member confirms with their password first. */
function DeleteAccount() {
    const [confirming, setConfirming] = useState(false);

    return (
        <section className="flex flex-col gap-4 rounded-xl border border-destructive/30 bg-destructive/5 p-4">
            <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                <div className="flex flex-col gap-1">
                    <h3 className="text-sm font-semibold">Delete account</h3>
                    <p className="text-xs text-muted-foreground">
                        Deletes your Thread, every Weigh-in, your body stats and Daily Target, and forgets your AI key.
                        This can't be undone.
                    </p>
                </div>
                {!confirming && (
                    <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="w-fit border-destructive/40 text-destructive"
                        onClick={() => setConfirming(true)}
                    >
                        <TrashBin /> Delete account
                    </Button>
                )}
            </div>

            {confirming && (
                <Form action="/settings/account" method="delete" noValidate className="flex flex-col gap-3">
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Your password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                autoFocus
                                disabled={processing}
                                hint="Type it to confirm it's you."
                                error={errors.password}
                            />
                            <div className="flex flex-wrap gap-2">
                                <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                                    {processing ? 'Deleting…' : 'Delete everything'}
                                </Button>
                                <Button type="button" variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                                    Keep my account
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            )}
        </section>
    );
}

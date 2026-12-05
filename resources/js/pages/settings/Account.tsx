import { Form, router, usePage } from '@inertiajs/react';
import { TrashBin } from '@gravity-ui/icons';
import { useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { SettingsGroup, SettingsLayout, SettingsRow, SettingsRows } from '@/layouts/settings-layout';

interface Member {
    name: string;
    email: string;
}

type Device = { key: string; name: string; current: boolean; last_active: string };

const keep = { preserveScroll: true } as const;

export default function Account({ devices, meal_photos }: { devices: Device[]; meal_photos: number }) {
    const member = usePage<{ member: Member }>().props.member;
    const others = devices.filter((device) => !device.current);
    const [signingOut, setSigningOut] = useState(false);

    return (
        <SettingsLayout
            title="Account and data"
            description="Who you are signed in as, where, and what happens to your data."
        >
            <SettingsGroup title="Account" description="Used to sign in. Your coach calls you by your first name.">
                <Form
                    action="/settings/account"
                    method="put"
                    options={keep}
                    className="flex flex-col gap-4 rounded-2xl border bg-card p-4"
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <div className="grid gap-4 sm:grid-cols-2">
                                <Field
                                    label="Name"
                                    name="name"
                                    defaultValue={member.name}
                                    autoComplete="name"
                                    hint="Shown in the sidebar and on Check-ins"
                                    error={errors.name}
                                />
                                <Field
                                    label="Email"
                                    name="email"
                                    type="email"
                                    defaultValue={member.email}
                                    autoComplete="email"
                                    hint="You sign in with it"
                                    error={errors.email}
                                />
                            </div>
                            <div className="flex items-center justify-end gap-3">
                                {recentlySuccessful && <span className="text-xs text-muted-foreground">Saved</span>}
                                <Button type="submit" size="sm" disabled={processing}>
                                    Save
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </SettingsGroup>

            <SettingsGroup
                title="Signed in"
                description="Sign out anywhere you don't recognise."
                action={
                    others.length > 0 &&
                    !signingOut && (
                        <Button variant="outline" size="sm" onClick={() => setSigningOut(true)}>
                            Sign out everywhere
                        </Button>
                    )
                }
            >
                <SettingsRows>
                    {devices.map((device) => (
                        <div key={device.key} className="flex items-center justify-between gap-4 px-4 py-3">
                            <div className="flex min-w-0 flex-col gap-0.5">
                                <span className="text-sm font-medium">{device.name}</span>
                                <span className="text-xs text-muted-foreground">
                                    {device.current ? 'This device' : `Active ${activeAgo(device.last_active)}`}
                                </span>
                            </div>
                            {device.current ? (
                                <Badge appearance="soft">Current</Badge>
                            ) : (
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => router.delete(`/settings/devices/${device.key}`, keep)}
                                >
                                    Sign out
                                </Button>
                            )}
                        </div>
                    ))}
                </SettingsRows>
                {signingOut && <SignOutEverywhere onDone={() => setSigningOut(false)} />}
            </SettingsGroup>

            <SettingsGroup title="Your data" description="Everything you logged belongs to you.">
                <SettingsRows>
                    <SettingsRow
                        title="Export my data"
                        description="Meals, Workouts, Weigh-ins and Memories as CSV, plus your meal photos"
                    >
                        <a
                            href="/settings/export"
                            download
                            className={buttonVariants({ variant: 'secondary', size: 'sm' })}
                        >
                            Export
                        </a>
                    </SettingsRow>
                    <SettingsRow
                        title="Delete my meal photos"
                        description={
                            meal_photos === 0
                                ? 'No meal photos kept'
                                : `${meal_photos} ${meal_photos === 1 ? 'photo' : 'photos'} · logged Meals stay, only the pictures go`
                        }
                    >
                        <DeleteMealPhotos count={meal_photos} />
                    </SettingsRow>
                </SettingsRows>
            </SettingsGroup>

            <DeleteAccount />
        </SettingsLayout>
    );
}

/** "Active 2 hours ago". */
function activeAgo(iso: string) {
    const minutes = Math.round((Date.now() - new Date(iso).getTime()) / 60_000);
    if (minutes < 2) return 'just now';
    if (minutes < 60) return `${minutes} minutes ago`;
    const hours = Math.round(minutes / 60);
    if (hours < 24) return `${hours} ${hours === 1 ? 'hour' : 'hours'} ago`;
    const days = Math.round(hours / 24);
    return `${days} ${days === 1 ? 'day' : 'days'} ago`;
}

/** Signing out everywhere else needs the password, so a found laptop can't lock the Member out. */
function SignOutEverywhere({ onDone }: { onDone: () => void }) {
    return (
        <Form
            action="/settings/devices"
            method="delete"
            options={keep}
            onSuccess={onDone}
            className="flex flex-col gap-3 rounded-2xl border bg-card p-4"
        >
            {({ errors, processing }) => (
                <>
                    <Field
                        label="Your password"
                        name="password"
                        type="password"
                        autoComplete="current-password"
                        autoFocus
                        hint="Every other device signs out. This one stays signed in."
                        error={errors.password}
                    />
                    <div className="flex flex-wrap gap-2">
                        <Button type="submit" size="sm" disabled={processing}>
                            Sign out everywhere else
                        </Button>
                        <Button type="button" variant="ghost" size="sm" onClick={onDone}>
                            Cancel
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

function DeleteMealPhotos({ count }: { count: number }) {
    const [confirming, setConfirming] = useState(false);

    if (count === 0) return null;
    if (!confirming) {
        return (
            <Button variant="secondary" size="sm" onClick={() => setConfirming(true)}>
                Delete
            </Button>
        );
    }

    return (
        <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                Keep
            </Button>
            <Button
                variant="destructive"
                size="sm"
                onClick={() =>
                    router.delete('/settings/meal-photos', { ...keep, onSuccess: () => setConfirming(false) })
                }
            >
                Delete {count} {count === 1 ? 'photo' : 'photos'}
            </Button>
        </div>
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
                        Deletes every Meal, Workout, Weigh-in, Memory and photo, and forgets your AI key. This can't be
                        undone.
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

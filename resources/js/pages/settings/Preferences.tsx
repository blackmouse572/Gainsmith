import { Link, router, useForm } from '@inertiajs/react';

import { Button, buttonVariants } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { SettingsGroup, SettingsLayout, SettingsRow, SettingsRows } from '@/layouts/settings-layout';
import type { Appearance } from '@/lib/appearance';
import type { Units } from '@/lib/units';

type Preferences = {
    units: Units;
    language: 'en' | 'vi';
    appearance: Appearance;
    week_starts: 'monday' | 'saturday' | 'sunday';
    reads_photos: boolean;
    asks_when_unsure: boolean;
    suggests_meals: boolean;
    remembers: boolean;
    edits_plan_from_chat: boolean;
    uses_instructions: boolean;
    converses: boolean;
    about_me: string;
    coach_style: string;
};

type ShownMemory = { id: number; text: string; saved_on: string };

const LONGEST = 1500;
const save = { preserveScroll: true, preserveState: true } as const;

const unitOptions = [
    { value: 'metric', label: 'kg · cm' },
    { value: 'imperial', label: 'lb · in' },
    { value: 'stone', label: 'st · lb' },
];
const appearanceOptions = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
];
const weekOptions = [
    { value: 'monday', label: 'Monday' },
    { value: 'saturday', label: 'Saturday' },
    { value: 'sunday', label: 'Sunday' },
];

const switches: { key: keyof Preferences; title: string; description: string }[] = [
    {
        key: 'reads_photos',
        title: 'Read meal photos',
        description: 'Works out Food Items and amounts from a plate photo',
    },
    {
        key: 'asks_when_unsure',
        title: 'Ask when unsure',
        description: 'One short question instead of guessing an amount',
    },
    {
        key: 'suggests_meals',
        title: 'Suggest a meal when behind pace',
        description: 'The afternoon check offers a Suggestion Card when protein or calories fall behind',
    },
    {
        key: 'remembers',
        title: 'Remember what you mention',
        description: 'Saved as Memories you can edit or forget on Context',
    },
    {
        key: 'edits_plan_from_chat',
        title: 'Update the Training Plan from chat',
        description: 'Lets "swap squats for leg press" change the plan, after you confirm',
    },
    {
        key: 'converses',
        title: 'Talk with the coach (beta)',
        description:
            'Small talk and questions go to a coach that can look things up and log Meals and Weigh-ins as you chat',
    },
];

export default function PreferencesPage({
    preferences,
    memories,
    more_memories,
}: {
    preferences: Preferences;
    memories: ShownMemory[];
    more_memories: number;
}) {
    const change = (next: Partial<Preferences>) =>
        router.put('/settings/preferences', { ...preferences, ...next }, save);

    return (
        <SettingsLayout title="Preferences" description="Make the coach work the way you do.">
            <SettingsGroup title="General" description="How numbers, words and colours show up.">
                <SettingsRows>
                    <SettingsRow title="Units" description="For Weigh-ins, body stats and lifted weights" stacked>
                        <Segmented
                            label="Units"
                            value={preferences.units}
                            options={unitOptions}
                            onChange={(units) => change({ units: units as Units })}
                        />
                    </SettingsRow>
                    <SettingsRow title="Language" description="For the coach's replies" stacked>
                        <NativeSelect
                            className="w-36 max-sm:w-full"
                            value={preferences.language}
                            onChange={(event) => change({ language: event.target.value as Preferences['language'] })}
                            aria-label="Language"
                        >
                            <NativeSelectOption value="en">English</NativeSelectOption>
                            <NativeSelectOption value="vi">Tiếng Việt</NativeSelectOption>
                        </NativeSelect>
                    </SettingsRow>
                    <SettingsRow
                        title="Appearance"
                        description={
                            preferences.appearance === 'system' ? 'System follows your device' : 'Same on every device'
                        }
                        stacked
                    >
                        <Segmented
                            label="Appearance"
                            value={preferences.appearance}
                            options={appearanceOptions}
                            onChange={(appearance) => change({ appearance: appearance as Appearance })}
                        />
                    </SettingsRow>
                    <SettingsRow title="Week starts on" description="Sets the Weekly Review's day" stacked>
                        <Segmented
                            label="Week starts on"
                            value={preferences.week_starts}
                            options={weekOptions}
                            onChange={(week_starts) =>
                                change({ week_starts: week_starts as Preferences['week_starts'] })
                            }
                        />
                    </SettingsRow>
                </SettingsRows>
            </SettingsGroup>

            <SettingsGroup
                title="How the coach works"
                description="What it may do on its own. Big changes always come as a Confirm Card first."
            >
                <SettingsRows>
                    {switches.map((setting) => (
                        <SettingsRow key={setting.key} title={setting.title} description={setting.description}>
                            <Switch
                                checked={preferences[setting.key] as boolean}
                                onCheckedChange={(on) => change({ [setting.key]: on })}
                                aria-label={setting.title}
                            />
                        </SettingsRow>
                    ))}
                </SettingsRows>
            </SettingsGroup>

            <CoachingStyle preferences={preferences} />

            <SettingsGroup
                title="Memories"
                description="What the coach has kept from your chats. Only you can see them."
                action={
                    <Link href="/context" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                        Open Context
                    </Link>
                }
            >
                {memories.length === 0 ? (
                    <p className="rounded-2xl border border-dashed px-4 py-5 text-sm text-muted-foreground">
                        Nothing yet. Tell the coach something lasting, like "I don't eat beef", and it shows up here.
                    </p>
                ) : (
                    <SettingsRows>
                        {memories.map((memory) => (
                            <div key={memory.id} className="flex items-center justify-between gap-4 px-4 py-3">
                                <div className="flex min-w-0 flex-col gap-0.5">
                                    <span className="text-sm font-medium">{memory.text}</span>
                                    <span className="text-xs text-muted-foreground">Saved {memory.saved_on}</span>
                                </div>
                                <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => router.delete(`/memories/${memory.id}`, save)}
                                    aria-label={`Forget "${memory.text}"`}
                                >
                                    Forget
                                </Button>
                            </div>
                        ))}
                    </SettingsRows>
                )}
                {more_memories > 0 && (
                    <p className="px-4 text-xs text-muted-foreground">
                        {more_memories} more on{' '}
                        <Link href="/context" className="text-foreground underline underline-offset-2">
                            Context
                        </Link>
                        , where you can edit them too.
                    </p>
                )}
            </SettingsGroup>
        </SettingsLayout>
    );
}

/** The Member's own instructions, added to every message while the switch is on. Saved with a button, not per key. */
function CoachingStyle({ preferences }: { preferences: Preferences }) {
    const form = useForm({ about_me: preferences.about_me, coach_style: preferences.coach_style });
    form.transform((data) => ({ ...preferences, ...data }));
    const submit = () => form.put('/settings/preferences', save);

    return (
        <SettingsGroup
            title="Coaching style"
            description="Added to every message, so you don't have to repeat yourself."
        >
            <SettingsRows>
                <SettingsRow title="Use my instructions" description="Turn them off for a while without losing them">
                    <Switch
                        checked={preferences.uses_instructions}
                        onCheckedChange={(on) =>
                            router.put('/settings/preferences', { ...preferences, uses_instructions: on }, save)
                        }
                        aria-label="Use my instructions"
                    />
                </SettingsRow>
                <form
                    className="flex flex-col gap-5 px-4 py-4"
                    onSubmit={(event) => {
                        event.preventDefault();
                        submit();
                    }}
                >
                    <Instructions
                        id="about_me"
                        label="About you"
                        placeholder="Office job, I train 4 times a week at 6 pm. Vietnamese food most days, no beef."
                        value={form.data.about_me}
                        error={form.errors.about_me}
                        onChange={(value) => form.setData('about_me', value)}
                    />
                    <Instructions
                        id="coach_style"
                        label="How the coach should talk"
                        placeholder="Short and direct. Numbers first, no pep talk."
                        value={form.data.coach_style}
                        error={form.errors.coach_style}
                        onChange={(value) => form.setData('coach_style', value)}
                    />
                    <div className="flex items-center justify-end gap-3">
                        {form.recentlySuccessful && <span className="text-xs text-muted-foreground">Saved</span>}
                        <Button type="submit" size="sm" disabled={!form.isDirty || form.processing}>
                            Save instructions
                        </Button>
                    </div>
                </form>
            </SettingsRows>
        </SettingsGroup>
    );
}

function Instructions({
    id,
    label,
    placeholder,
    value,
    error,
    onChange,
}: {
    id: string;
    label: string;
    placeholder: string;
    value: string;
    error?: string;
    onChange: (value: string) => void;
}) {
    return (
        <div className="flex flex-col gap-2">
            <label htmlFor={id} className="text-sm font-medium">
                {label}
            </label>
            <Textarea
                id={id}
                rows={5}
                className="min-h-32"
                placeholder={placeholder}
                value={value}
                maxLength={LONGEST}
                aria-invalid={error ? true : undefined}
                onChange={(event) => onChange(event.target.value)}
            />
            <span className={error ? 'text-xs text-destructive' : 'text-xs text-muted-foreground tabular-nums'}>
                {error ?? `${value.length.toLocaleString('en')} / ${LONGEST.toLocaleString('en')}`}
            </span>
        </div>
    );
}

/** A segmented control: one of a few options, all visible at once. */
function Segmented({
    label,
    value,
    options,
    onChange,
}: {
    label: string;
    value: string;
    options: { value: string; label: string }[];
    onChange: (value: string) => void;
}) {
    return (
        <Tabs value={value} onValueChange={(next) => onChange(String(next))} className="max-sm:w-full">
            <TabsList className="h-10! w-72 rounded-xl p-1 max-sm:w-full" aria-label={label}>
                {options.map((option) => (
                    <TabsTrigger key={option.value} value={option.value} className="rounded-lg px-3">
                        {option.label}
                    </TabsTrigger>
                ))}
            </TabsList>
        </Tabs>
    );
}

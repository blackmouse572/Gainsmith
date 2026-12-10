import { ArrowRight, Camera, CircleCheck, TextAlignLeft } from '@gravity-ui/icons';
import { Link, router } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { ChoiceTile, ChoiceTiles } from '@/components/onboarding/choice-tile';
import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { DayEditor } from '@/components/plan/day-editor';
import { PlanDays } from '@/components/plan/plan-days';
import { weekdayList, type PlanOutline } from '@/components/plan/types';
import { Button, buttonVariants } from '@/components/ui/button';
import { Orb } from '@/components/ui/orb';
import { ShimmeringText } from '@/components/ui/shimmering-text';
import { Textarea } from '@/components/ui/textarea';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';

type Props = { progress: OnboardingProgress; draft: PlanOutline | null; current: PlanOutline | null };
type Choice = 'photo' | 'text' | 'skip';
type Errors = { text?: string; photo?: string };

const EXAMPLE = `T2 · Push: Bench press 60kg 4x8, OHP 35kg 3x10, Dips 3x12
T4 · Pull: Deadlift 90kg 3x5, Lat pulldown 4x10
T6 · Legs: Squat 70kg 4x8, RDL 3x10
T7 · Arms: Curl 4x12, Triceps pushdown 4x12`;

export default function TrainingPlan({ progress, draft, current }: Props) {
    if (draft) return <ConfirmPlan progress={progress} draft={draft} />;

    return <SharePlan progress={progress} current={current} />;
}

function SharePlan({ progress, current }: { progress: OnboardingProgress; current: PlanOutline | null }) {
    const [choice, setChoice] = useState<Choice>('photo');
    const [typing, setTyping] = useState(false);
    const [text, setText] = useState('');
    const [photo, setPhoto] = useState<File>();
    const [reading, setReading] = useState(false);
    const [errors, setErrors] = useState<Errors>({});
    const picker = useRef<HTMLInputElement>(null);

    const read = (data: { text: string } | { photo: File }) =>
        router.post('/onboarding/training-plan', data, {
            forceFormData: 'photo' in data,
            onStart: () => {
                setReading(true);
                setErrors({});
            },
            onError: (failed) => {
                setErrors(failed);
                setPhoto(undefined);
            },
            onFinish: () => setReading(false),
        });

    const pick = (file: File | undefined) => {
        if (!file) return;
        setPhoto(file);
        read({ photo: file });
    };

    const proceed = () => {
        if (choice === 'photo') picker.current?.click();
        else if (choice === 'text') setTyping(true);
        else router.visit('/onboarding');
    };

    const photoInput = (
        <input
            ref={picker}
            type="file"
            accept="image/*"
            className="hidden"
            onChange={(event) => pick(event.target.files?.[0])}
        />
    );

    if (photo) {
        return (
            <OnboardingLayout>
                <OnboardingHeader
                    progress={progress}
                    title="Reading your plan"
                    subtitle="This takes a few seconds. You can check everything before it's saved."
                />
                <div className="mt-6 flex items-center gap-2.5 rounded-xl border bg-card px-3.5 py-3">
                    <CircleCheck className="size-4 flex-none text-success" />
                    <span className="min-w-0 flex-1 truncate text-sm">
                        {photo.name} · {(photo.size / 1024 / 1024).toFixed(1)} MB
                    </span>
                </div>
                <p className="mt-4 flex items-center gap-2 text-xs text-muted-foreground">
                    <Orb className="size-4 text-primary" />
                    <ShimmeringText text="Reading your plan…" />
                </p>
                <OnboardingActions>
                    <Button variant="plate" size="lg" disabled>
                        Reading…
                    </Button>
                </OnboardingActions>
            </OnboardingLayout>
        );
    }

    if (typing) {
        return (
            <OnboardingLayout>
                <OnboardingHeader
                    progress={progress}
                    back={null}
                    title="Type or paste your plan"
                    subtitle="Any format works. We turn it into Planned Days you can check."
                />
                <div className="mt-6 flex flex-col gap-1.5">
                    <label htmlFor="plan-text" className="text-sm font-medium">
                        Your Training Plan
                    </label>
                    <Textarea
                        id="plan-text"
                        autoFocus
                        rows={7}
                        value={text}
                        placeholder={EXAMPLE}
                        aria-invalid={errors.text ? true : undefined}
                        onChange={(event) => setText(event.target.value)}
                        className="min-h-40 bg-card dark:bg-card"
                    />
                    {errors.text ? (
                        <p className="text-xs text-destructive">{errors.text}</p>
                    ) : (
                        <p className="text-xs text-muted-foreground">
                            One day per line is easiest. Vietnamese day names (T2, T4) are fine.
                        </p>
                    )}
                </div>
                <OnboardingActions>
                    <Button variant="ghost" size="lg" className="w-auto px-8" onClick={() => setTyping(false)}>
                        Back
                    </Button>
                    <Button size="lg" className="flex-1" disabled={reading} onClick={() => read({ text })}>
                        {reading ? 'Reading…' : 'Read my plan'}
                    </Button>
                </OnboardingActions>
            </OnboardingLayout>
        );
    }

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Do you follow a Training Plan?"
                subtitle="Share it and we'll compare each Workout you log with what was planned."
            />
            {photoInput}
            <ChoiceTiles value={choice} onValueChange={setChoice} aria-label="Training Plan" className="mt-6">
                <ChoiceTile
                    value="photo"
                    icon={<Camera />}
                    title="Photo of your PT's plan"
                    description="Snap the sheet. We read the days, exercises and sets."
                />
                <ChoiceTile
                    value="text"
                    icon={<TextAlignLeft />}
                    title="Type or paste it"
                    description="From Notes, Zalo or wherever your plan lives."
                />
                <ChoiceTile
                    value="skip"
                    icon={<ArrowRight />}
                    title={current ? `Keep ${current.name}` : 'Skip for now'}
                    description={
                        current ? 'Your saved plan stays as it is.' : 'No plan yet? Just log Workouts as you go.'
                    }
                />
            </ChoiceTiles>
            {errors.photo && <p className="mt-3 text-xs text-destructive">{errors.photo}</p>}
            <OnboardingActions>
                <Button size="lg" onClick={proceed}>
                    Continue
                </Button>
            </OnboardingActions>
        </OnboardingLayout>
    );
}

function ConfirmPlan({ progress, draft }: { progress: OnboardingProgress; draft: PlanOutline }) {
    const [editing, setEditing] = useState<number>();
    const [saving, setSaving] = useState(false);
    const editingDay = draft.days.find((day) => day.id === editing);

    const discard = () => router.delete('/onboarding/training-plan');
    const save = () =>
        router.post('/onboarding/training-plan/confirmation', undefined, {
            onStart: () => setSaving(true),
            onFinish: () => setSaving(false),
        });

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Is this your plan?"
                subtitle="Here's what we read. Fix anything before it becomes your Planned Days."
            />

            <section className="mt-6 flex flex-col rounded-[18px] border bg-muted p-1">
                <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                    <span className="size-1.5 rounded-full bg-foreground" />
                    Training Plan
                </header>
                <div className="flex flex-col gap-3 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                    <div className="flex flex-col gap-1">
                        <h2 className="font-display text-lg leading-tight font-semibold">
                            {draft.days.length} Planned {draft.days.length === 1 ? 'Day' : 'Days'} a week
                        </h2>
                        <p className="text-sm text-muted-foreground">
                            {draft.name} · {weekdayList(draft.days)}.
                        </p>
                    </div>
                    {editingDay ? (
                        <DayEditor key={editingDay.id} day={editingDay} onDone={() => setEditing(undefined)} />
                    ) : (
                        <PlanDays
                            days={draft.days}
                            action={(day) => (
                                <Button variant="secondary" size="sm" onClick={() => setEditing(day.id)}>
                                    Edit
                                </Button>
                            )}
                        />
                    )}
                </div>
                <div className="flex justify-end gap-2 px-1.5 pt-2 pb-1">
                    <Button variant="ghost" size="sm" onClick={discard}>
                        Cancel
                    </Button>
                    <Button size="sm" onClick={save} disabled={saving || editing !== undefined}>
                        Save plan
                    </Button>
                </div>
            </section>

            <OnboardingActions>
                <Link
                    href="/onboarding/training-plan"
                    method="delete"
                    as="button"
                    className={buttonVariants({ variant: 'ghost', size: 'lg' })}
                >
                    {draft.source === 'photo' ? 'Retake the photo' : 'Type it again'}
                </Link>
            </OnboardingActions>
        </OnboardingLayout>
    );
}

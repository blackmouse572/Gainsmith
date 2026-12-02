import { Form } from '@inertiajs/react';
import { Field as FieldPrimitive } from '@base-ui/react/field';
import { useState } from 'react';

import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { RememberedNote } from '@/components/thread/remembered-note';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { ToggleChip } from '@/components/ui/toggle';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';

interface Props {
    progress: OnboardingProgress;
    suggested_loves: string[];
    suggested_avoids: string[];
    answers: { loves: string[]; avoids: string[]; note: string | null };
}

export default function FoodPreferences({ progress, suggested_loves, suggested_avoids, answers }: Props) {
    const [loves, setLoves] = useState(answers.loves);
    const [avoids, setAvoids] = useState(answers.avoids);
    const [note, setNote] = useState(answers.note ?? '');
    const foods = loves.length + avoids.length;
    const hasNote = note.trim() !== '';

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="What do you like to eat?"
                subtitle="Pick a few. We suggest meals from these when you're behind pace."
            />

            <Form action="/onboarding/food" method="put" noValidate className="mt-6 flex flex-1 flex-col">
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-5">
                            <ChipGroup
                                label="Foods you love"
                                name="loves[]"
                                options={suggested_loves}
                                picked={loves}
                                onChange={setLoves}
                            />
                            <ChipGroup
                                label="Foods to avoid"
                                name="avoids[]"
                                options={suggested_avoids}
                                picked={avoids}
                                onChange={setAvoids}
                            />

                            <FieldPrimitive.Root invalid={Boolean(errors.note)} className="flex flex-col gap-1.5">
                                <FieldPrimitive.Label className="text-sm font-medium">
                                    Anything else?
                                </FieldPrimitive.Label>
                                <Textarea
                                    name="note"
                                    value={note}
                                    onChange={(event) => setNote(event.target.value)}
                                    placeholder="A budget, an allergy, where you eat lunch…"
                                    maxLength={140}
                                    aria-invalid={errors.note ? true : undefined}
                                    className="min-h-[72px] bg-card dark:bg-card"
                                />
                                {errors.note && <p className="text-xs text-destructive">{errors.note}</p>}
                            </FieldPrimitive.Root>

                            {(foods > 0 || hasNote) && (
                                <RememberedNote href={null} className="self-start">
                                    {rememberedSummary(foods, hasNote)}
                                </RememberedNote>
                            )}
                        </div>

                        <OnboardingActions>
                            <Button type="submit" size="lg" disabled={processing}>
                                {foods > 0 || hasNote ? 'Continue' : 'Skip for now'}
                            </Button>
                        </OnboardingActions>
                    </>
                )}
            </Form>
        </OnboardingLayout>
    );
}

function ChipGroup({
    label,
    name,
    options,
    picked,
    onChange,
}: {
    label: string;
    name: string;
    options: string[];
    picked: string[];
    onChange: (picked: string[]) => void;
}) {
    const toggle = (food: string, pressed: boolean) =>
        onChange(pressed ? [...picked, food] : picked.filter((each) => each !== food));

    return (
        <fieldset className="flex flex-col gap-2.5">
            <legend className="mb-2.5 text-sm font-medium">{label}</legend>
            <div className="flex flex-wrap gap-2">
                {options.map((food) => (
                    <ToggleChip
                        key={food}
                        pressed={picked.includes(food)}
                        onPressedChange={(pressed) => toggle(food, pressed)}
                    >
                        {food}
                    </ToggleChip>
                ))}
            </div>
            {picked.map((food) => (
                <input key={food} type="hidden" name={name} value={food} />
            ))}
        </fieldset>
    );
}

function rememberedSummary(foods: number, hasNote: boolean) {
    const parts = [];
    if (foods > 0) parts.push(foods === 1 ? '1 food' : `${foods} foods`);
    if (hasNote) parts.push('your note');

    return `${parts.join(' and ')}, as Memories you can edit in Context.`;
}

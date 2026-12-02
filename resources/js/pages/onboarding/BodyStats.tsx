import { Form } from '@inertiajs/react';
import { Field as FieldPrimitive } from '@base-ui/react/field';
import { useMemo, useState } from 'react';

import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';

type Sex = 'male' | 'female' | 'unspecified';

interface Props {
    progress: OnboardingProgress;
    stats: {
        sex: Sex;
        age: number;
        height_cm: number;
        goal_weight_kg: number;
        training_days: number;
    } | null;
    current_weight_kg: number | null;
    time_zone: string;
}

const sexes: { value: Sex; label: string }[] = [
    { value: 'male', label: 'Male' },
    { value: 'female', label: 'Female' },
    { value: 'unspecified', label: 'Rather not say' },
];

export default function BodyStats({ progress, stats, current_weight_kg, time_zone }: Props) {
    const [sex, setSex] = useState<Sex>(stats?.sex ?? 'male');
    const timeZones = useMemo(() => {
        const zones = Intl.supportedValuesOf('timeZone');
        return zones.includes(time_zone) ? zones : [time_zone, ...zones];
    }, [time_zone]);

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Tell us about your body"
                subtitle="We use this to work out how much you need to eat to gain."
            />

            <Form action="/onboarding/body" method="put" noValidate className="mt-6 flex flex-1 flex-col">
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-[18px]">
                            <div className="flex flex-col gap-1.5">
                                <span id="sex-label" className="text-sm font-medium">
                                    Sex, for the calorie maths
                                </span>
                                <input type="hidden" name="sex" value={sex} />
                                <Tabs value={sex} onValueChange={(value) => setSex(value as Sex)}>
                                    <TabsList aria-labelledby="sex-label" className="h-10 w-full">
                                        {sexes.map((option) => (
                                            <TabsTrigger key={option.value} value={option.value}>
                                                {option.label}
                                            </TabsTrigger>
                                        ))}
                                    </TabsList>
                                </Tabs>
                                {errors.sex && <p className="text-xs text-destructive">{errors.sex}</p>}
                            </div>

                            <div className="grid grid-cols-2 gap-3">
                                <Field
                                    label="Age"
                                    name="age"
                                    unit="yrs"
                                    inputMode="numeric"
                                    defaultValue={stats?.age}
                                    error={errors.age}
                                />
                                <Field
                                    label="Height"
                                    name="height_cm"
                                    unit="cm"
                                    inputMode="decimal"
                                    defaultValue={stats?.height_cm}
                                    error={errors.height_cm}
                                />
                                <Field
                                    label="Current weight"
                                    name="current_weight_kg"
                                    unit="kg"
                                    inputMode="decimal"
                                    defaultValue={current_weight_kg ?? undefined}
                                    error={errors.current_weight_kg}
                                />
                                <Field
                                    label="Goal weight"
                                    name="goal_weight_kg"
                                    unit="kg"
                                    inputMode="decimal"
                                    defaultValue={stats?.goal_weight_kg}
                                    error={errors.goal_weight_kg}
                                />
                            </div>

                            <Field
                                label="Training days a week"
                                name="training_days"
                                unit="days"
                                inputMode="numeric"
                                defaultValue={stats?.training_days}
                                hint="Count gym sessions only. Walking to work doesn't need to go here."
                                error={errors.training_days}
                            />

                            <FieldPrimitive.Root invalid={Boolean(errors.time_zone)} className="flex flex-col gap-1.5">
                                <FieldPrimitive.Label className="text-sm font-medium">Time zone</FieldPrimitive.Label>
                                <NativeSelect
                                    name="time_zone"
                                    defaultValue={time_zone}
                                    className="w-full [&_select]:h-11 [&_select]:rounded-lg [&_select]:bg-card [&_select]:px-3 [&_select]:text-base dark:[&_select]:bg-card"
                                >
                                    {timeZones.map((zone) => (
                                        <NativeSelectOption key={zone} value={zone}>
                                            {zone.replaceAll('_', ' ')}
                                        </NativeSelectOption>
                                    ))}
                                </NativeSelect>
                                {errors.time_zone ? (
                                    <p className="text-xs text-destructive">{errors.time_zone}</p>
                                ) : (
                                    <FieldPrimitive.Description className="text-xs text-muted-foreground">
                                        Your Day runs from 4 AM to 4 AM here.
                                    </FieldPrimitive.Description>
                                )}
                            </FieldPrimitive.Root>
                        </div>

                        <OnboardingActions>
                            <Button type="submit" size="lg" disabled={processing}>
                                Continue
                            </Button>
                        </OnboardingActions>
                    </>
                )}
            </Form>
        </OnboardingLayout>
    );
}

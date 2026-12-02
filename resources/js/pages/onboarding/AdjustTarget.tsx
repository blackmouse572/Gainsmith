import { CircleExclamation } from '@gravity-ui/icons';
import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardKicker } from '@/components/ui/card';
import { Field } from '@/components/ui/field';
import { formatKg, formatNumber, formatRoughDate, goalDate } from '@/lib/format';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';
import { cn } from '@/lib/utils';

import { roundPace, weeklyGainKg, type TargetPlan } from './types';

const ON_TRACK = { min: 0.25, max: 0.5 };

export default function AdjustTarget({ progress, plan }: { progress: OnboardingProgress; plan: TargetPlan }) {
    const [calories, setCalories] = useState(String(plan.estimate.calories));
    const kcal = Number(calories);

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                back="/onboarding/daily-target"
                title="Adjust your target"
                subtitle="Change either number. We show what it means for your pace before you save."
            />

            <Form
                action="/onboarding/daily-target/adjust"
                method="post"
                noValidate
                className="mt-6 flex flex-1 flex-col"
            >
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-[18px]">
                            <Field
                                label="Calories a day"
                                name="calories"
                                unit="kcal"
                                inputMode="numeric"
                                value={calories}
                                onChange={(event) => setCalories(event.target.value.replace(/[^\d]/g, ''))}
                                hint={`Ours was ${formatNumber(plan.estimate.calories)}.`}
                                error={errors.calories}
                            />
                            <Field
                                label="Protein a day"
                                name="protein_g"
                                unit="g"
                                inputMode="numeric"
                                defaultValue={plan.estimate.protein_g}
                                hint={`Ours was ${plan.estimate.protein_g} g.`}
                                error={errors.protein_g}
                            />
                            {Number.isFinite(kcal) && kcal > 0 && <NewPace plan={plan} calories={kcal} />}
                        </div>

                        <OnboardingActions>
                            <Link
                                href="/onboarding/daily-target"
                                className={cn(buttonVariants({ variant: 'ghost', size: 'lg' }), 'w-auto px-8')}
                            >
                                Cancel
                            </Link>
                            <Button type="submit" size="lg" className="flex-1" disabled={processing}>
                                Save target
                            </Button>
                        </OnboardingActions>
                    </>
                )}
            </Form>
        </OnboardingLayout>
    );
}

function NewPace({ plan, calories }: { plan: TargetPlan; calories: number }) {
    const gain = weeklyGainKg(plan, calories);
    const pace = roundPace(gain);
    const reachesGoal = goalDate(plan.weight_kg, plan.goal_weight_kg, gain);
    const ours = goalDate(plan.weight_kg, plan.goal_weight_kg, plan.weekly_gain_kg);

    return (
        <Card aria-live="polite">
            <CardHeader>
                <CardKicker>New pace</CardKicker>
            </CardHeader>
            <CardContent className="flex flex-col gap-2">
                <p className="font-display text-lg font-semibold tracking-tight">
                    {gain > 0 ? `About ${formatKg(pace)} kg a week` : "You won't gain at this number"}
                </p>
                <p className="text-sm text-muted-foreground">
                    {reachesGoal
                        ? `${formatKg(plan.goal_weight_kg)} kg around ${formatRoughDate(reachesGoal)}${compare(reachesGoal, ours)}.`
                        : 'Eat above what you burn to gain weight.'}
                    {gain > ON_TRACK.max && ' Expect a little more fat gain at this pace.'}
                </p>
                {gain > ON_TRACK.max && (
                    <Badge tone="warning" className="w-fit">
                        <CircleExclamation />
                        Faster than we'd suggest
                    </Badge>
                )}
                {gain < ON_TRACK.min && (
                    <Badge tone="warning" className="w-fit">
                        <CircleExclamation />
                        Slower than we'd suggest
                    </Badge>
                )}
            </CardContent>
        </Card>
    );
}

function compare(date: Date, ours: Date | null) {
    if (!ours) return '';
    const weeks = Math.round((ours.getTime() - date.getTime()) / (7 * 24 * 60 * 60 * 1000));
    if (weeks >= 2) return `, ${weeks} weeks sooner`;
    if (weeks <= -2) return `, ${-weeks} weeks later`;
    return '';
}

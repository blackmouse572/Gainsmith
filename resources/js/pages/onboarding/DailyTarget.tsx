import { Pencil } from '@gravity-ui/icons';
import { Form, Link } from '@inertiajs/react';

import { ItemGroup, ListRow } from '@/components/app/list-row';
import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardKicker, CardTitle } from '@/components/ui/card';
import { formatKg, formatNumber, formatRoughDate, goalDate } from '@/lib/format';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';

import { roundPace, type TargetPlan } from './types';

export default function DailyTarget({ progress, plan }: { progress: OnboardingProgress; plan: TargetPlan }) {
    const { estimate } = plan;
    const pace = roundPace(plan.weekly_gain_kg);
    const reachesGoal = goalDate(plan.weight_kg, plan.goal_weight_kg, plan.weekly_gain_kg);

    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                title="Your Daily Target"
                subtitle={`Eat this each day to gain about ${formatKg(pace)} kg a week${
                    reachesGoal
                        ? `, reaching ${formatKg(plan.goal_weight_kg)} kg around ${formatRoughDate(reachesGoal)}`
                        : ''
                }.`}
            />

            <section className="mt-5 flex flex-col gap-3.5">
                <Card>
                    <CardHeader>
                        <CardKicker>Daily Target</CardKicker>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-3.5">
                        <CardTitle className="text-lg">Every day, starting today</CardTitle>
                        <div className="flex items-baseline gap-6 font-display tracking-tight">
                            <Amount value={formatNumber(estimate.calories)} unit="kcal" />
                            <Amount value={formatNumber(estimate.protein_g)} unit="g protein" />
                        </div>
                        <ItemGroup>
                            <ListRow
                                title={`You burn about ${formatNumber(estimate.maintenance_kcal)} kcal`}
                                meta={`${plan.age} y, ${formatKg(plan.height_cm)} cm, ${formatKg(plan.weight_kg)} kg, training ${plan.training_days} ${plan.training_days === 1 ? 'day' : 'days'} a week`}
                                trailing={formatNumber(estimate.maintenance_kcal)}
                            />
                            <ListRow
                                title="Surplus to gain"
                                meta="Enough to build muscle without much fat"
                                trailing={`+${formatNumber(estimate.surplus_kcal)}`}
                            />
                            <ListRow
                                title="Protein"
                                meta={`${estimate.protein_g_per_kg} g per kg of body weight`}
                                trailing={`${estimate.protein_g} g`}
                            />
                        </ItemGroup>
                    </CardContent>
                </Card>

                <p className="text-xs text-muted-foreground">
                    Your Weekly Review checks your weight every Sunday at 20:00 and suggests a new target if you're off
                    pace.
                </p>

                <div className="grid grid-cols-2 gap-2">
                    <Link
                        href="/onboarding/daily-target/adjust"
                        className={buttonVariants({ variant: 'outline' })}
                        data-slot="button"
                        data-variant="outline"
                    >
                        <Pencil />
                        Adjust
                    </Link>
                    <Link
                        href="/onboarding/daily-target/pt"
                        className={buttonVariants({ variant: 'outline' })}
                        data-slot="button"
                        data-variant="outline"
                    >
                        Use my PT's numbers
                    </Link>
                </div>
            </section>

            <Form action="/onboarding/daily-target" method="post" className="flex flex-1 flex-col">
                {({ processing }) => (
                    <OnboardingActions>
                        <Button type="submit" size="lg" variant="plate" disabled={processing}>
                            Start logging
                        </Button>
                    </OnboardingActions>
                )}
            </Form>
        </OnboardingLayout>
    );
}

function Amount({ value, unit }: { value: string; unit: string }) {
    return (
        <div>
            <span className="text-[2rem] leading-none font-bold">{value}</span>
            <span className="ml-1 font-sans text-sm text-muted-foreground">{unit}</span>
        </div>
    );
}

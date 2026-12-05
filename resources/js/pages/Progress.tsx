import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { WeeklyReviews } from '@/components/progress/weekly-reviews';
import type { WeeklyReviewCardData } from '@/components/thread/types';
import { EatingChart } from '@/components/progress/eating-chart';
import { PersonalRecords } from '@/components/progress/personal-records';
import { StrengthChart } from '@/components/progress/strength-chart';
import {
    formatDay,
    type Progress as ProgressData,
    type Range,
    signedKg,
    WEIGH_INS_FOR_AN_AVERAGE,
} from '@/components/progress/types';
import { WeightChart } from '@/components/progress/weight-chart';
import { buttonVariants } from '@/components/ui/button';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { AppLayout } from '@/layouts/app-layout';
import { formatBodyWeight, formatWeight, type Units, useUnits } from '@/lib/units';

const ranges: { value: Range; label: string; span: string }[] = [
    { value: 'week', label: 'Week', span: 'this week' },
    { value: 'month', label: 'Month', span: 'in four weeks' },
    { value: 'quarter', label: '3 months', span: 'in three months' },
];

export default function Progress({
    progress,
    weekly_reviews,
}: {
    progress: ProgressData;
    weekly_reviews: WeeklyReviewCardData[];
}) {
    const { range, today, weight, eating, strength } = progress;
    const units = useUnits();
    const [chosen, setChosen] = useState<number>();
    const selected = strength.find((exercise) => exercise.id === chosen) ?? strength[0];
    const firstDay = weight.days[0]?.day;

    const changeRange = (next: Range) =>
        router.get('/progress', next === 'month' ? {} : { range: next }, {
            only: ['progress'],
            preserveScroll: true,
            preserveState: true,
            replace: true,
        });

    return (
        <AppLayout
            title="Progress"
            subtitle={firstDay ? `${formatDay(firstDay)} – today` : undefined}
            actions={
                <Link href="/exercises" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                    Exercises
                </Link>
            }
        >
            <div className="mx-auto flex max-w-6xl flex-col gap-5 px-4 py-6 lg:px-8 lg:py-8">
                <div className="flex flex-wrap items-end justify-between gap-4">
                    <div className="flex flex-col gap-1">
                        <h2 className="font-display text-2xl leading-tight font-semibold tracking-tight text-balance lg:text-[28px]">
                            {headline(progress, units)}
                        </h2>
                        <p className="text-sm text-pretty text-muted-foreground">{subline(progress, units)}</p>
                    </div>
                    <Tabs value={range} onValueChange={(value) => changeRange(value as Range)}>
                        <TabsList className="h-10! rounded-xl p-1">
                            {ranges.map((option) => (
                                <TabsTrigger key={option.value} value={option.value} className="rounded-lg px-4">
                                    {option.label}
                                </TabsTrigger>
                            ))}
                        </TabsList>
                    </Tabs>
                </div>

                <WeightChart weight={weight} today={today} />

                <div className="grid items-start gap-5 lg:grid-cols-2">
                    <EatingChart eating={eating} range={range} today={today} />
                    <StrengthChart strength={strength} selected={selected} onSelect={setChosen} />
                </div>

                <div className="grid items-start gap-5 lg:grid-cols-2">
                    <WeeklyReviews reviews={weekly_reviews} />
                    <PersonalRecords strength={strength} selected={selected?.id} onSelect={setChosen} />
                </div>
            </div>
        </AppLayout>
    );
}

function headline({ range, weight }: ProgressData, units: Units) {
    if (weight.weigh_ins === 0) {
        return 'Your progress starts with your first Weigh-in';
    }
    if (weight.average_kg === null) {
        return 'Your progress starts with your next Weigh-in';
    }
    const change = weight.range_change_kg ?? 0;
    const span = ranges.find((option) => option.value === range)?.span;
    if (Math.abs(change) < 0.1) {
        return `Holding steady ${span}`;
    }
    return `${change > 0 ? 'Up' : 'Down'} ${formatWeight(Math.abs(change), units)} ${span}`;
}

function subline({ weight }: ProgressData, units: Units) {
    if (weight.average_kg === null) {
        const toGo = Math.max(WEIGH_INS_FOR_AN_AVERAGE - weight.weigh_ins, 0);
        return toGo > 0
            ? `Charts fill in as you log. ${toGo} more ${toGo === 1 ? 'Weigh-in' : 'Weigh-ins'} and your trend appears; just talk to the Thread.`
            : 'Weigh in again this week and your 7-day average appears.';
    }
    const parts = [`7-day average ${formatBodyWeight(weight.average_kg, units)}`];
    if (weight.week_change_kg !== null) {
        parts.push(`${signedKg(weight.week_change_kg, units)} on last week`);
    }
    if (weight.pace_kg !== null && weight.goal_kg !== null) {
        parts.push(
            `target pace ${signedKg(weight.pace_kg, units)} a week toward ${formatBodyWeight(weight.goal_kg, units)}`,
        );
    }
    return `${parts.join(', ')}.`;
}

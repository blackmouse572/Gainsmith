import { Link } from '@inertiajs/react';
import { Plus } from '@gravity-ui/icons';
import { CartesianGrid, Line, LineChart, XAxis, YAxis } from 'recharts';

import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardKicker, CardTitle } from '@/components/ui/card';
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ToggleChip } from '@/components/ui/toggle';

import { type Units, useUnits, weightUnit, weightValue } from '@/lib/units';

import { ChartEmpty, ChartLegend } from './chart-parts';
import { formatDay, type Strength, type TopSet, topSet } from './types';

const config = {
    lifted: { label: 'Top set', color: 'var(--color-chart-2)' },
} satisfies ChartConfig;

/** Round the axis out to whole plates (5 kg) or a couple of reps, so ticks read cleanly. */
const kgDomain: [(min: number) => number, (max: number) => number] = [
    (min) => Math.max(0, Math.floor((min - 2.5) / 5) * 5),
    (max) => Math.ceil((max + 2.5) / 5) * 5,
];
const repsDomain: [(min: number) => number, (max: number) => number] = [
    (min) => Math.max(0, min - 2),
    (max) => max + 2,
];

/** How many Exercises get a chip before the rest move into the select. */
const CHIPS = 3;

export function StrengthChart({
    strength,
    selected,
    onSelect,
}: {
    strength: Strength[];
    selected: Strength | undefined;
    onSelect: (id: number) => void;
}) {
    const units = useUnits();
    return (
        <Card>
            <CardHeader>
                <CardKicker>Strength · top set per session</CardKicker>
            </CardHeader>
            <CardContent className="flex flex-col gap-3">
                {!selected ? (
                    <>
                        <CardTitle className="text-lg">No Workouts yet</CardTitle>
                        <ChartEmpty
                            icon={<Plus />}
                            title="Your top sets and PRs show up here"
                            action={
                                <Link href="/" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                                    <Plus />
                                    Log a Workout
                                </Link>
                            }
                        >
                            Log your first session in the Thread, like "bench 60x8x3". Each Exercise gets its own chart
                            with personal records marked.
                        </ChartEmpty>
                    </>
                ) : (
                    <>
                        <CardTitle className="text-lg">{title(selected, units)}</CardTitle>
                        <ExercisePicker strength={strength} selected={selected} onSelect={onSelect} />
                        <SessionsChart exercise={selected} />
                    </>
                )}
            </CardContent>
        </Card>
    );
}

function ExercisePicker({
    strength,
    selected,
    onSelect,
}: {
    strength: Strength[];
    selected: Strength;
    onSelect: (id: number) => void;
}) {
    const chips = strength.slice(0, CHIPS);
    const rest = strength.slice(CHIPS);

    return (
        <div className="flex flex-wrap items-center gap-1.5">
            {chips.map((exercise) => (
                <ToggleChip
                    key={exercise.id}
                    size="sm"
                    pressed={exercise.id === selected.id}
                    onPressedChange={() => onSelect(exercise.id)}
                    className="pl-2.5 [&_svg]:hidden"
                >
                    {exercise.name}
                </ToggleChip>
            ))}
            {rest.length > 0 && (
                <NativeSelect
                    size="sm"
                    aria-label="Choose an Exercise"
                    value={rest.some((exercise) => exercise.id === selected.id) ? selected.id : ''}
                    onChange={(event) => onSelect(Number(event.target.value))}
                >
                    <NativeSelectOption value="" disabled>
                        All Exercises
                    </NativeSelectOption>
                    {rest.map((exercise) => (
                        <NativeSelectOption key={exercise.id} value={exercise.id}>
                            {exercise.name}
                        </NativeSelectOption>
                    ))}
                </NativeSelect>
            )}
        </div>
    );
}

function SessionsChart({ exercise }: { exercise: Strength }) {
    const units = useUnits();
    if (exercise.sessions.length === 0) {
        return (
            <p className="py-10 text-center text-sm text-muted-foreground">
                No {exercise.name} in this range. Your last session was {formatDay(exercise.last_day)}; pick a longer
                range to see it.
            </p>
        );
    }

    const bodyweight = exercise.best.weight_kg === null;
    const data = exercise.sessions.map((set, index) => ({
        ...set,
        key: index,
        lifted: bodyweight ? set.reps : Math.round(weightValue(set.weight_kg ?? 0, units) * 10) / 10,
    }));

    return (
        <>
            <ChartContainer config={config} className="aspect-auto h-44 w-full">
                <LineChart data={data} margin={{ top: 8, right: 10, left: 0, bottom: 0 }}>
                    <CartesianGrid vertical={false} />
                    <XAxis
                        dataKey="key"
                        tickLine={false}
                        axisLine={false}
                        tickMargin={8}
                        minTickGap={32}
                        tickFormatter={(index: number) => formatDay(data[index]?.day ?? '')}
                    />
                    <YAxis
                        tickLine={false}
                        axisLine={false}
                        width={60}
                        tickCount={3}
                        allowDecimals={false}
                        domain={bodyweight ? repsDomain : kgDomain}
                        tickFormatter={(value: number) => (bodyweight ? `${value}` : `${value} ${weightUnit(units)}`)}
                    />
                    <ChartTooltip
                        content={
                            <ChartTooltipContent
                                labelFormatter={(_, rows) =>
                                    formatDay((rows[0]?.payload as TopSet | undefined)?.day ?? '')
                                }
                                formatter={(_, __, item) => {
                                    const set = item.payload as TopSet;
                                    return `${topSet(set, units)}${set.record ? ' · PR' : ''}`;
                                }}
                            />
                        }
                    />
                    <Line
                        dataKey="lifted"
                        type="linear"
                        stroke="var(--color-lifted)"
                        strokeWidth={2}
                        isAnimationActive={false}
                        dot={({ cx, cy, payload, index }) => (
                            <circle
                                key={index}
                                cx={cx}
                                cy={cy}
                                r={payload.record ? 5 : 3.5}
                                fill={payload.record ? 'var(--color-plate)' : 'var(--color-lifted)'}
                                stroke="var(--color-card)"
                                strokeWidth={payload.record ? 2 : 0}
                            />
                        )}
                    />
                </LineChart>
            </ChartContainer>
            <ChartLegend
                items={[
                    {
                        label: bodyweight ? 'Most reps each session' : 'Heaviest set each session',
                        mark: 'line',
                        color: 'var(--color-chart-2)',
                    },
                    { label: 'Personal record', mark: 'dot', color: 'var(--color-plate)' },
                ]}
            />
        </>
    );
}

function title(exercise: Strength, units: Units) {
    const best = `${exercise.name} ${topSet(exercise.best, units)}`;
    return exercise.new_record ? `${best}, a new PR` : `${best}, your best`;
}

import { WeightHanging } from '@gravity-ui/icons';
import { CartesianGrid, ComposedChart, Line, Scatter, XAxis, YAxis } from 'recharts';

import { Card, CardContent, CardKicker, CardHeader, CardTitle } from '@/components/ui/card';
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';

import { formatBodyWeight, type Units, useUnits, weightUnit, weightValue } from '@/lib/units';

import { formatDay, signedKg, type Weight, type WeightDay, WEIGH_INS_FOR_AN_AVERAGE } from './types';
import { ChartLegend, ChartEmpty } from './chart-parts';

const config = {
    weight_kg: { label: 'Daily Weigh-in', color: 'var(--color-chart-1)' },
    average_kg: { label: '7-day average', color: 'var(--color-chart-2)' },
    target_kg: { label: 'Target pace', color: 'var(--color-chart-3)' },
} satisfies ChartConfig;

export function WeightChart({ weight, today }: { weight: Weight; today: string }) {
    const units = useUnits();
    const unit = weightUnit(units);
    const inUnits = (kg: number | null) => (kg === null ? null : weightValue(kg, units));
    const days = weight.days.map((day) => ({
        ...day,
        weight_kg: inUnits(day.weight_kg),
        average_kg: inUnits(day.average_kg),
        target_kg: inUnits(day.target_kg),
    }));
    const averaged = weight.average_kg !== null;
    const toGo = Math.max(WEIGH_INS_FOR_AN_AVERAGE - weight.weigh_ins, 0);

    return (
        <Card>
            <CardHeader>
                <CardKicker>Weight · daily Weigh-ins</CardKicker>
            </CardHeader>
            <CardContent className="flex flex-col gap-3">
                <CardTitle className="text-lg">{title(weight, units)}</CardTitle>
                {weight.weigh_ins === 0 ? (
                    <ChartEmpty icon={<WeightHanging />} title="No Weigh-ins yet">
                        Tell the Thread your weight after the bathroom in the morning, like "
                        {formatBodyWeight(61.2, units)}". After {WEIGH_INS_FOR_AN_AVERAGE} Weigh-ins you'll see your
                        7-day average here.
                    </ChartEmpty>
                ) : (
                    <>
                        <div className="relative">
                            <ChartContainer config={config} className="aspect-auto h-64 w-full">
                                <ComposedChart data={days} margin={{ top: 8, right: 8, left: 0, bottom: 0 }}>
                                    <CartesianGrid vertical={false} />
                                    <XAxis
                                        dataKey="day"
                                        tickLine={false}
                                        axisLine={false}
                                        tickMargin={10}
                                        minTickGap={40}
                                        tickFormatter={(day: string) => formatDay(day, today)}
                                    />
                                    <YAxis
                                        tickLine={false}
                                        axisLine={false}
                                        width={52}
                                        domain={[
                                            (min: number) => Math.floor(min - 0.5),
                                            (max: number) => Math.ceil(max + 0.5),
                                        ]}
                                        allowDecimals={false}
                                        tickFormatter={(value: number) => `${value} ${unit}`}
                                    />
                                    <ChartTooltip
                                        content={
                                            <ChartTooltipContent
                                                labelFormatter={(_, rows) =>
                                                    formatDay(
                                                        (rows[0]?.payload as WeightDay | undefined)?.day ?? '',
                                                        today,
                                                    )
                                                }
                                                formatter={(value) => `${Number(value).toFixed(1)} ${unit}`}
                                            />
                                        }
                                    />
                                    <Line
                                        dataKey="target_kg"
                                        type="linear"
                                        stroke="var(--color-target_kg)"
                                        strokeWidth={1.5}
                                        strokeDasharray="5 4"
                                        dot={false}
                                        activeDot={false}
                                        isAnimationActive={false}
                                    />
                                    <Line
                                        dataKey="average_kg"
                                        type="monotone"
                                        stroke="var(--color-average_kg)"
                                        strokeWidth={2}
                                        dot={false}
                                        connectNulls
                                        isAnimationActive={false}
                                    />
                                    <Scatter
                                        dataKey="weight_kg"
                                        fill="var(--color-weight_kg)"
                                        isAnimationActive={false}
                                    />
                                </ComposedChart>
                            </ChartContainer>
                            {!averaged && (
                                <p className="pointer-events-none absolute inset-x-0 top-6 mx-auto w-fit max-w-sm rounded-lg border bg-card/90 px-3 py-2 text-center text-sm text-muted-foreground">
                                    <span className="block font-medium text-foreground">
                                        Weigh in on {toGo} more {toGo === 1 ? 'morning' : 'mornings'}
                                    </span>
                                    Then you'll see your 7-day average
                                    {weight.pace_kg !== null &&
                                        ` against a target pace of ${signedKg(weight.pace_kg, units)} a week`}
                                    .
                                </p>
                            )}
                        </div>
                        <ChartLegend
                            items={[
                                { label: 'Daily Weigh-in', mark: 'dot', color: 'var(--color-chart-1)' },
                                averaged && { label: '7-day average', mark: 'line', color: 'var(--color-chart-2)' },
                                averaged &&
                                    weight.pace_kg !== null && {
                                        label: `Target pace, ${signedKg(weight.pace_kg, units)} a week`,
                                        mark: 'dashed',
                                        color: 'var(--color-chart-3)',
                                    },
                            ]}
                        />
                    </>
                )}
            </CardContent>
        </Card>
    );
}

function title(weight: Weight, units: Units) {
    if (weight.average_kg !== null) {
        const change = weight.week_change_kg === null ? '' : `, ${signedKg(weight.week_change_kg, units)} on last week`;
        return `${formatBodyWeight(weight.average_kg, units)} 7-day average${change}`;
    }
    if (weight.latest_kg !== null) {
        return weight.weigh_ins === 1
            ? `${formatBodyWeight(weight.latest_kg, units)}, your first Weigh-in`
            : `${formatBodyWeight(weight.latest_kg, units)}, your latest Weigh-in`;
    }
    return 'Your weight trend';
}

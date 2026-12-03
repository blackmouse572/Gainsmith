import { Link } from '@inertiajs/react';
import { Camera } from '@gravity-ui/icons';
import { Bar, BarChart, CartesianGrid, Cell, ReferenceLine, XAxis, YAxis } from 'recharts';

import { buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardKicker, CardTitle } from '@/components/ui/card';
import { type ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';

import { ChartEmpty, ChartLegend, StatTile } from './chart-parts';
import { type Eating, type EatingBar, formatDay, formatKcal, formatWeekday, type Range } from './types';

const config = {
    kcal: { label: 'Calories', color: 'var(--color-chart-2)' },
} satisfies ChartConfig;

export function EatingChart({ eating, range, today }: { eating: Eating; range: Range; today: string }) {
    const daily = range === 'week';
    const logged = eating.bars.some((bar) => bar.logged_days > 0);
    const { week } = eating;

    return (
        <Card>
            <CardHeader>
                <CardKicker>{daily ? 'Calories · this week' : 'Calories · weekly average'}</CardKicker>
            </CardHeader>
            <CardContent className="flex flex-col gap-3">
                <CardTitle className="text-lg">{logged ? title(eating) : 'Nothing logged yet'}</CardTitle>
                {!logged ? (
                    <ChartEmpty
                        icon={<Camera />}
                        title="Your week fills in as you eat"
                        action={
                            <Link href="/" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                                <Camera />
                                Log a meal
                            </Link>
                        }
                    >
                        Send a photo of your next plate or type what you ate. Calories and protein against your Daily
                        Target show up here.
                    </ChartEmpty>
                ) : (
                    <>
                        <ChartContainer config={config} className="aspect-auto h-52 w-full">
                            <BarChart data={eating.bars} margin={{ top: 18, right: 8, left: 0, bottom: 0 }}>
                                <CartesianGrid vertical={false} />
                                <XAxis
                                    dataKey="until"
                                    tickLine={false}
                                    axisLine={false}
                                    tickMargin={8}
                                    tickFormatter={(day: string) =>
                                        daily ? formatWeekday(day, today) : formatDay(day, today)
                                    }
                                />
                                <YAxis
                                    tickLine={false}
                                    axisLine={false}
                                    width={36}
                                    tickFormatter={(kcal: number) => (kcal >= 1000 ? `${kcal / 1000}k` : String(kcal))}
                                />
                                <ChartTooltip
                                    cursor={false}
                                    content={
                                        <ChartTooltipContent
                                            labelFormatter={(_, rows) => barLabel(rows[0]?.payload as EatingBar, today)}
                                            formatter={(value, _, item) => {
                                                const bar = item.payload as EatingBar;
                                                return `${formatKcal(Number(value))} kcal · ${bar.protein_g} g`;
                                            }}
                                        />
                                    }
                                />
                                <Bar dataKey="kcal" radius={6} maxBarSize={40} isAnimationActive={false}>
                                    {eating.bars.map((bar) => (
                                        <Cell key={bar.until} fill={fill(bar)} />
                                    ))}
                                </Bar>
                                {eating.target_kcal !== null && (
                                    <ReferenceLine y={eating.target_kcal} strokeDasharray="5 4" strokeWidth={1.5} />
                                )}
                            </BarChart>
                        </ChartContainer>
                        <ChartLegend
                            items={[
                                { label: 'Hit target', mark: 'square', color: 'var(--color-chart-2)' },
                                { label: 'Under target', mark: 'square', color: 'var(--color-chart-3)' },
                                daily && { label: 'Today so far', mark: 'square', color: 'var(--color-plate)' },
                                eating.target_kcal !== null && {
                                    label: `Target ${formatKcal(eating.target_kcal)}`,
                                    mark: 'dashed',
                                    color: 'var(--color-foreground)',
                                },
                            ]}
                        />
                        <div className="grid grid-cols-3 gap-2">
                            <StatTile
                                value={week.kcal === null ? '–' : formatKcal(week.kcal)}
                                label="kcal / day this week"
                            />
                            <StatTile
                                value={week.protein_g === null ? '–' : `${week.protein_g} g`}
                                label={
                                    eating.target_protein_g === null
                                        ? 'protein / day'
                                        : `protein · target ${eating.target_protein_g}`
                                }
                            />
                            <StatTile value={`${week.days_on_target} of ${week.logged_days}`} label="days on target" />
                        </div>
                    </>
                )}
            </CardContent>
        </Card>
    );
}

function title({ week, target_kcal }: Eating) {
    if (week.kcal === null) {
        return 'Today is your first logged Day';
    }
    const averaging = `Averaging ${formatKcal(week.kcal)} kcal`;
    if (target_kcal === null) {
        return averaging;
    }
    const gap = week.kcal - target_kcal;
    if (gap === 0) {
        return `${averaging}, right on target`;
    }
    return `${averaging}, ${formatKcal(Math.abs(gap))} ${gap > 0 ? 'over' : 'under'} target`;
}

function fill(bar: EatingBar) {
    if (bar.so_far) {
        return 'color-mix(in srgb, var(--color-plate) 35%, transparent)';
    }
    return bar.on_target ? 'var(--color-chart-2)' : 'var(--color-chart-3)';
}

function barLabel(bar: EatingBar | undefined, today: string) {
    if (!bar) {
        return '';
    }
    if (bar.from === bar.until) {
        return bar.so_far ? 'Today so far' : formatDay(bar.from, today);
    }
    const days = bar.logged_days === 1 ? '1 logged Day' : `${bar.logged_days} logged Days`;
    return `${formatDay(bar.from)} – ${formatDay(bar.until, today)} · ${days}`;
}

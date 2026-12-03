import { type MonthOfUsage, type UsagePurpose, providers } from '@/components/ai/types';
import { formatNumber } from '@/lib/format';

const lineLabels: Record<UsagePurpose, (count: number) => string> = {
    message: (count) => `Messages · ${formatNumber(count)}`,
    meal_photo: (count) => `Meal photos · ${formatNumber(count)}`,
    check_in: () => 'Check-ins and Weekly Review',
};

/** "$0.42"; "under $0.01" for a sliver of a cent. */
export function formatSpend(dollars: number) {
    if (dollars > 0 && dollars < 0.005) return 'under $0.01';

    return new Intl.NumberFormat('en', { style: 'currency', currency: 'USD' }).format(dollars);
}

/** "21¢" below a dollar, "$1.40" above. */
function formatPerDay(dollars: number) {
    if (dollars >= 1) return formatSpend(dollars);
    const cents = dollars * 100;
    if (cents > 0 && cents < 0.5) return 'under 1¢';

    return `${Math.round(cents)}¢`;
}

/** Usage: this month's estimated spend on the Member's own key, by what it was for, and the daily average. */
export function UsageSummary({ usage }: { usage: MonthOfUsage }) {
    const provider = providers[usage.provider].name;

    return (
        <section className="flex flex-col rounded-[18px] border bg-muted p-1" aria-label="This month's usage">
            <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <span className="size-1.5 rounded-full bg-muted-foreground" />
                {usage.month} · {provider}
            </header>
            <div className="flex flex-col gap-3 rounded-[14px] border bg-card p-4 shadow-xs dark:shadow-none">
                <h3 className="font-display text-xl font-semibold tracking-tight">
                    {formatSpend(usage.cost)} so far this month
                </h3>
                <dl className="flex flex-col gap-1.5 text-sm">
                    {usage.lines
                        .filter((line) => line.purpose === 'message' || line.cost > 0)
                        .map((line) => (
                            <div key={line.purpose} className="flex justify-between gap-4">
                                <dt className="text-muted-foreground">{lineLabels[line.purpose](line.count)}</dt>
                                <dd className="tabular-nums">{formatSpend(line.cost)}</dd>
                            </div>
                        ))}
                </dl>
                <p className="text-xs text-muted-foreground">
                    About <span className="font-medium text-foreground">{formatPerDay(usage.cost_per_day)} a day</span>{' '}
                    and {formatNumber(usage.tokens_per_day)} tokens a day. Gainsmith adds nothing on top.
                </p>
                {usage.partly_priced && (
                    <p className="text-xs text-muted-foreground">
                        Some calls ran on a model {provider} lists without a price, so they aren't in this estimate.
                    </p>
                )}
            </div>
        </section>
    );
}

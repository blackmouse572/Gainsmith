import { type ComponentProps, type CSSProperties, type ReactNode, createContext, useContext, useId } from 'react';
import * as RechartsPrimitive from 'recharts';

import { cn } from '@/lib/utils';

/**
 * shadcn's Chart, ported by hand for Recharts 3 while the registry is blocked. Each series in the config
 * becomes a `--color-<key>` variable on the container, so marks write `var(--color-weight)` and follow the theme.
 */
export type ChartConfig = Record<string, { label?: ReactNode; color?: string }>;

const ChartContext = createContext<{ config: ChartConfig } | null>(null);

function useChart() {
    const context = useContext(ChartContext);
    if (!context) {
        throw new Error('useChart must be used within a <ChartContainer />');
    }
    return context;
}

function ChartContainer({
    id,
    className,
    children,
    config,
    style,
    ...props
}: ComponentProps<'div'> & {
    config: ChartConfig;
    children: ComponentProps<typeof RechartsPrimitive.ResponsiveContainer>['children'];
}) {
    const uniqueId = useId();
    const colors = Object.fromEntries(
        Object.entries(config)
            .filter(([, item]) => item.color)
            .map(([key, item]) => [`--color-${key}`, item.color]),
    ) as CSSProperties;

    return (
        <ChartContext.Provider value={{ config }}>
            <div
                data-slot="chart"
                data-chart={id ?? uniqueId}
                style={{ ...colors, ...style }}
                className={cn(
                    'flex aspect-video justify-center text-xs',
                    '[&_.recharts-cartesian-axis-tick_text]:fill-muted-foreground [&_.recharts-cartesian-grid_line]:stroke-border',
                    '[&_.recharts-curve.recharts-tooltip-cursor]:stroke-border [&_.recharts-rectangle.recharts-tooltip-cursor]:fill-muted',
                    '[&_.recharts-reference-line_line]:stroke-foreground [&_.recharts-dot[stroke=#fff]]:stroke-transparent',
                    '[&_.recharts-layer]:outline-hidden [&_.recharts-sector]:outline-hidden [&_.recharts-surface]:outline-hidden',
                    className,
                )}
                {...props}
            >
                <RechartsPrimitive.ResponsiveContainer>{children}</RechartsPrimitive.ResponsiveContainer>
            </div>
        </ChartContext.Provider>
    );
}

const ChartTooltip = RechartsPrimitive.Tooltip;

type TooltipItem = {
    dataKey?: string | number | ((entry: unknown) => unknown);
    name?: string | number;
    value?: unknown;
    color?: string;
    payload?: Record<string, unknown>;
};

/** The tooltip card: a label and one row per series, coloured by the config. */
function ChartTooltipContent({
    active,
    payload,
    label,
    labelFormatter,
    formatter,
    className,
}: {
    active?: boolean;
    payload?: readonly TooltipItem[];
    label?: ReactNode;
    labelFormatter?: (label: ReactNode, payload: readonly TooltipItem[]) => ReactNode;
    formatter?: (value: unknown, key: string, item: TooltipItem) => ReactNode;
    className?: string;
}) {
    const { config } = useChart();
    const rows = (payload ?? []).filter((item) => item.value !== null && item.value !== undefined);

    if (!active || rows.length === 0) {
        return null;
    }

    return (
        <div
            className={cn(
                'grid min-w-32 gap-1.5 rounded-lg border bg-popover px-2.5 py-1.5 text-xs text-popover-foreground shadow-xl',
                className,
            )}
        >
            <div className="font-medium">{labelFormatter ? labelFormatter(label, rows) : label}</div>
            {rows.map((item) => {
                const key = String(item.dataKey ?? item.name ?? '');
                const series = config[key];
                return (
                    <div key={key} className="flex items-center gap-2">
                        <span
                            className="size-2 shrink-0 rounded-[2px]"
                            style={{ background: series?.color ?? item.color }}
                        />
                        <span className="text-muted-foreground">{series?.label ?? item.name}</span>
                        <span className="ml-auto font-mono font-medium text-foreground tabular-nums">
                            {formatter ? formatter(item.value, key, item) : String(item.value)}
                        </span>
                    </div>
                );
            })}
        </div>
    );
}

export { ChartContainer, ChartTooltip, ChartTooltipContent, useChart };

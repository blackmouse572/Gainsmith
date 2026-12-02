import { LayoutSideContentLeft, Magnifier, Plus } from '@gravity-ui/icons';
import { Link, usePage } from '@inertiajs/react';

import { BrandMark } from '@/components/app/brand-mark';
import { destinations, isActive } from '@/components/app/nav';
import { Kbd } from '@/components/ui/kbd';
import { cn } from '@/lib/utils';

export interface TodaySummary {
    kcal: { eaten: number; target: number };
    protein: { eaten: number; target: number };
}

interface Props {
    today?: TodaySummary | null;
    onNavigate?: () => void;
    onCollapse?: () => void;
    collapseLabel?: string;
    collapsed?: boolean;
    className?: string;
}

/** Left sidebar of the app shell: our own inset-shell sidebar, drawn from the Doop AppSidebar component. */
export function AppSidebar({
    today,
    onNavigate,
    onCollapse,
    collapseLabel = 'Collapse sidebar',
    collapsed = false,
    className,
}: Props) {
    const { url } = usePage();

    return (
        <aside
            data-collapsed={collapsed || undefined}
            className={cn(
                'flex h-full w-62 flex-col gap-1 overflow-hidden px-2.5 py-3 transition-[width] duration-300 ease-out',
                collapsed && 'w-14 px-2',
                className,
            )}
        >
            <div className={cn('flex items-center gap-2.5 px-1.5 pt-1 pb-2.5', collapsed && 'flex-col px-0')}>
                <BrandMark />
                <span
                    className={cn('flex-1 font-display text-base font-semibold tracking-tight', collapsed && 'sr-only')}
                >
                    Gainsmith
                </span>
                {onCollapse && (
                    <button
                        type="button"
                        onClick={onCollapse}
                        aria-label={collapseLabel}
                        title={collapseLabel}
                        aria-expanded={!collapsed}
                        className="grid size-7 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-accent"
                    >
                        <LayoutSideContentLeft className="size-4" />
                    </button>
                )}
            </div>

            <button
                type="button"
                disabled
                title="Search arrives with a later ticket"
                aria-label="Search"
                className={cn(
                    'flex h-[34px] shrink-0 items-center gap-2 rounded-md border bg-card px-2.5 text-sm whitespace-nowrap text-muted-foreground disabled:cursor-not-allowed',
                    collapsed && 'justify-center px-0',
                )}
            >
                <Magnifier className="size-4 shrink-0" />
                {!collapsed && (
                    <>
                        <span className="flex-1 text-left">Search</span>
                        <Kbd>⌘K</Kbd>
                    </>
                )}
            </button>

            <Link
                href="/"
                onClick={onNavigate}
                title={collapsed ? 'Log something' : undefined}
                className={cn(
                    'mt-1.5 mb-2 flex h-[34px] shrink-0 items-center gap-2 rounded-md px-2.5 text-sm font-medium whitespace-nowrap hover:bg-accent',
                    collapsed && 'justify-center px-0',
                )}
            >
                <Plus className="size-4 shrink-0 text-plate" />
                <span className={cn(collapsed && 'sr-only')}>Log something</span>
            </Link>

            <nav aria-label="Main" className="flex flex-col gap-0.5">
                {destinations.map((destination) => {
                    const active = isActive(destination, url);
                    const Icon = active ? destination.activeIcon : destination.icon;

                    return (
                        <Link
                            key={destination.key}
                            href={destination.href}
                            onClick={onNavigate}
                            aria-current={active ? 'page' : undefined}
                            title={collapsed ? destination.label : undefined}
                            className={cn(
                                'flex h-[34px] shrink-0 items-center gap-2.5 rounded-md px-2.5 text-sm font-medium whitespace-nowrap text-muted-foreground hover:text-foreground',
                                collapsed && 'justify-center px-0',
                                active &&
                                    'bg-card text-foreground shadow-[0_0_0_1px_var(--color-border),0_1px_2px_rgb(0_0_0/0.05)]',
                            )}
                        >
                            <Icon className="size-4 shrink-0" />
                            <span className={cn(collapsed && 'sr-only')}>{destination.label}</span>
                        </Link>
                    );
                })}
            </nav>

            {!collapsed && (
                <>
                    <div className="mx-2.5 mt-4 text-[11px] font-semibold tracking-wide whitespace-nowrap text-muted-foreground uppercase">
                        Today
                    </div>
                    <TodayBars today={today} />
                </>
            )}
        </aside>
    );
}

function TodayBars({ today }: { today?: TodaySummary | null }) {
    return (
        <div className="mx-1 flex flex-col gap-1.5 rounded-[12px] border bg-card p-3">
            <Bar label="Calories" unit="" value={today?.kcal} tone="bg-plate" />
            <Bar label="Protein" unit=" g" value={today?.protein} tone="bg-foreground" />
        </div>
    );
}

function Bar({
    label,
    unit,
    value,
    tone,
}: {
    label: string;
    unit: string;
    value?: { eaten: number; target: number };
    tone: string;
}) {
    const fill = value && value.target > 0 ? Math.min(100, Math.round((value.eaten / value.target) * 10) * 10) : 0;

    return (
        <>
            <div className="flex justify-between text-xs text-muted-foreground">
                <span>{label}</span>
                <b className="font-medium text-foreground tabular-nums">
                    {value ? `${value.eaten.toLocaleString('en')} / ${value.target.toLocaleString('en')}${unit}` : '—'}
                </b>
            </div>
            <div
                role="progressbar"
                aria-label={label}
                aria-valuenow={fill}
                aria-valuemin={0}
                aria-valuemax={100}
                className="mb-1 h-[5px] overflow-hidden rounded-full bg-muted"
            >
                <i className={cn('block h-full rounded-full transition-[width]', tone)} style={{ width: `${fill}%` }} />
            </div>
        </>
    );
}

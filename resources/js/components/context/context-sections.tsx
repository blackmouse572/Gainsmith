import { CloudArrowUpIn, Picture, Sparkles } from '@gravity-ui/icons';
import type { ComponentType, ReactNode, SVGProps } from 'react';

import { type Body, type DailyTarget, shortDate, targetMeta } from '@/components/context/types';
import { formatKg, formatNumber } from '@/lib/format';
import { cn } from '@/lib/utils';

/** One Context section: a small uppercase heading with an optional count and action, then its content. */
export function ContextSection({
    title,
    count,
    action,
    children,
}: {
    title: string;
    count?: number;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section aria-label={title} className="flex flex-col gap-2.5">
            <header className="flex h-5 items-center gap-2">
                <h3 className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                    {title}
                    {count !== undefined && count > 0 && <span className="ml-1.5">· {count}</span>}
                </h3>
                {action && <div className="ml-auto text-xs">{action}</div>}
            </header>
            {children}
        </section>
    );
}

export function DailyTargetRows({ target }: { target: DailyTarget }) {
    const meta = targetMeta(target);

    return (
        <div className="flex flex-col divide-y overflow-hidden rounded-xl border bg-card">
            <Row title={`${formatNumber(target.calories)} kcal a day`} meta={meta} />
            <Row title={`${formatNumber(target.protein_g)} g protein a day`} meta={meta} />
        </div>
    );
}

function Row({ title, meta }: { title: string; meta: string }) {
    return (
        <div className="flex flex-col gap-0.5 py-3 pr-3 pl-3.5">
            <span className="text-sm font-medium">{title}</span>
            <span className="text-xs text-muted-foreground">{meta}</span>
        </div>
    );
}

/** Body stats as a grid of figures: four with labels on the page, three compact ones in the WorkPanel. */
export function BodyGrid({ body, compact = false }: { body: Body; compact?: boolean }) {
    const averaged = body.weigh_ins_this_week > 1;
    const change = body.weight_kg - body.started_kg;
    const signedChange = `${change > 0 ? '+' : change < 0 ? '−' : ''}${formatKg(Math.abs(change))}`;

    const cells = compact
        ? [
              { value: formatKg(body.weight_kg), label: averaged ? 'kg · 7-day avg' : 'kg · latest' },
              { value: formatKg(body.height_cm), label: 'cm' },
              { value: formatKg(body.goal_weight_kg), label: 'kg goal' },
          ]
        : [
              {
                  value: `${formatKg(body.weight_kg)} kg`,
                  label: averaged ? '7-day average' : `Latest Weigh-in · ${shortDate(body.weighed_at)}`,
              },
              { value: `${formatKg(body.height_cm)} cm`, label: 'Height' },
              { value: `${signedChange} kg`, label: `Since you started, ${shortDate(body.started_at)}` },
              { value: `${formatKg(body.goal_weight_kg)} kg`, label: 'Goal' },
          ];

    return (
        <dl
            className={cn(
                'grid overflow-hidden rounded-xl border bg-border gap-px',
                compact ? 'grid-cols-3' : 'grid-cols-2',
            )}
        >
            {cells.map((cell) => (
                <div
                    key={cell.label}
                    className={cn('flex flex-col bg-card', compact ? 'gap-1.5 px-3 py-3' : 'gap-2.5 px-3.5 py-4')}
                >
                    <dd
                        className={cn(
                            'font-display font-semibold tracking-tight tabular-nums',
                            compact ? 'text-lg' : 'text-xl',
                        )}
                    >
                        {cell.value}
                    </dd>
                    <dt className="order-last text-xs text-muted-foreground">{cell.label}</dt>
                </div>
            ))}
        </dl>
    );
}

/** A dashed placeholder for a section with nothing in it yet. */
export function EmptyPanel({
    icon: Icon,
    title,
    children,
}: {
    icon: ComponentType<SVGProps<SVGSVGElement>>;
    title: string;
    children: ReactNode;
}) {
    return (
        <div className="flex flex-col items-center gap-1.5 rounded-xl border border-dashed px-5 py-6 text-center">
            <Icon className="mb-1 size-5 text-muted-foreground" />
            <p className="text-sm font-medium">{title}</p>
            <p className="text-xs text-pretty text-muted-foreground">{children}</p>
        </div>
    );
}

export function NoMemories() {
    return (
        <EmptyPanel icon={Sparkles} title="Nothing remembered yet">
            Tell the Thread things like "I don't eat beef" or "I train at 6 AM" and they'll appear here for you to
            check.
        </EmptyPanel>
    );
}

export function NoTrainingPlan() {
    return (
        <EmptyPanel icon={CloudArrowUpIn} title="Add your Training Plan">
            A photo of your PT's plan or a screenshot works. Send it in the Thread once plans are ready.
        </EmptyPanel>
    );
}

export function NoPhotos() {
    return (
        <EmptyPanel icon={Picture} title="No photos yet">
            Meal photos and your PT's plan show here once you send them in the Thread.
        </EmptyPanel>
    );
}

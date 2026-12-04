import { CloudArrowUpIn, Picture, Sparkles } from '@gravity-ui/icons';
import NumberFlow from '@number-flow/react';
import type { ComponentType, ReactNode, SVGProps } from 'react';

import { ListRow } from '@/components/app/list-row';
import { type Body, type DailyTarget, type Photo, shortDate, targetMeta } from '@/components/context/types';
import { PlanDays } from '@/components/plan/plan-days';
import { Button } from '@/components/ui/button';
import type { PlanOutline } from '@/components/plan/types';
import { formatNumber } from '@/lib/format';
import { formatHeight, useUnits, weightUnit, weightValue } from '@/lib/units';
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

/** The Daily Target as two rows. With `onEdit` each row has Edit, which opens both numbers in one editor. */
export function DailyTargetRows({ target, onEdit }: { target: DailyTarget; onEdit?: () => void }) {
    const meta = targetMeta(target);

    return (
        <div className="flex flex-col divide-y overflow-hidden rounded-xl border bg-soft">
            <Row title={`${formatNumber(target.calories)} kcal a day`} meta={meta} onEdit={onEdit} label="calories" />
            <Row
                title={`${formatNumber(target.protein_g)} g protein a day`}
                meta={meta}
                onEdit={onEdit}
                label="protein"
            />
        </div>
    );
}

function Row({ title, meta, onEdit, label }: { title: string; meta: string; onEdit?: () => void; label: string }) {
    return (
        <div className="flex items-center justify-between gap-3 py-3 pr-3 pl-3.5">
            <div className="flex min-w-0 flex-col gap-0.5">
                <span className="text-sm font-medium">{title}</span>
                <span className="text-xs text-muted-foreground">{meta}</span>
            </div>
            {onEdit && (
                <Button
                    variant="secondary"
                    size="sm"
                    className="rounded-full"
                    aria-label={`Edit ${label}`}
                    onClick={onEdit}
                >
                    Edit
                </Button>
            )}
        </div>
    );
}

interface Cell {
    value: number;
    /** Shown as is instead of a rolling number, for "5 ft 8 in". */
    text?: string;
    suffix?: string;
    signed?: boolean;
    label: string;
}

/** Body stats as a grid of figures that roll to new values (NumberFlow): four on the page, three compact in the WorkPanel. */
export function BodyGrid({ body, compact = false }: { body: Body; compact?: boolean }) {
    const units = useUnits();
    const unit = weightUnit(units);
    const inUnits = (kg: number) => Math.round(weightValue(kg, units) * 10) / 10;
    const averaged = body.weigh_ins_this_week > 1;
    const change = inUnits(body.weight_kg - body.started_kg);
    const height =
        units === 'metric'
            ? { value: body.height_cm, suffix: ' cm' }
            : { value: body.height_cm, text: formatHeight(body.height_cm, units) };

    const cells: Cell[] = compact
        ? [
              { value: inUnits(body.weight_kg), label: averaged ? `${unit} · 7-day avg` : `${unit} · latest` },
              units === 'metric' ? { value: body.height_cm, label: 'cm' } : { ...height, label: 'Height' },
              { value: inUnits(body.goal_weight_kg), label: `${unit} goal` },
          ]
        : [
              {
                  value: inUnits(body.weight_kg),
                  suffix: ` ${unit}`,
                  label: averaged ? '7-day average' : `Latest Weigh-in · ${shortDate(body.weighed_at)}`,
              },
              { ...height, label: 'Height' },
              {
                  value: change,
                  suffix: ` ${unit}`,
                  signed: true,
                  label: `Since you started, ${shortDate(body.started_at)}`,
              },
              { value: inUnits(body.goal_weight_kg), suffix: ` ${unit}`, label: 'Goal' },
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
                    className={cn('flex flex-col bg-soft', compact ? 'gap-1.5 px-3 py-3' : 'gap-2.5 px-3.5 py-4')}
                >
                    <dd
                        className={cn(
                            'font-display font-semibold tracking-tight tabular-nums',
                            compact ? 'text-lg' : 'text-xl',
                        )}
                    >
                        {cell.text ?? (
                            <NumberFlow
                                value={cell.value}
                                suffix={cell.suffix}
                                format={{ maximumFractionDigits: 1, signDisplay: cell.signed ? 'exceptZero' : 'auto' }}
                            />
                        )}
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
            Paste your PT's plan in the Thread and confirm it there. We'll compare each Workout with it.
        </EmptyPanel>
    );
}

/** The current Training Plan: its name and source, then its Planned Days. */
export function TrainingPlanSection({ plan }: { plan: PlanOutline | null }) {
    if (!plan) return <NoTrainingPlan />;

    return (
        <div className="flex flex-col gap-3">
            <ListRow
                title={`${plan.name} · ${plan.days.length} ${plan.days.length === 1 ? 'day' : 'days'} a week`}
                meta={`${plan.source === 'photo' ? "Read from your PT's photo" : 'Read from your text'}. Send a new plan in the Thread to replace it.`}
            />
            <PlanDays days={plan.days} />
        </div>
    );
}

/** The latest photos the Member sent in the Thread, plates and PT sheets alike. */
export function PhotoGrid({ photos }: { photos: Photo[] }) {
    if (photos.length === 0) return <NoPhotos />;

    return (
        <ul className="grid grid-cols-3 gap-2">
            {photos.map((photo) => (
                <li key={photo.url}>
                    <a href={photo.url} target="_blank" rel="noreferrer" className="group flex flex-col gap-1">
                        <img
                            src={photo.url}
                            alt={photo.caption || 'A photo you sent'}
                            loading="lazy"
                            className="aspect-square w-full rounded-[10px] border object-cover transition-opacity group-hover:opacity-90"
                        />
                        <span className="truncate text-xs text-muted-foreground">
                            {photo.caption || shortDate(photo.sent_at)}
                        </span>
                    </a>
                </li>
            ))}
        </ul>
    );
}

export function NoPhotos() {
    return (
        <EmptyPanel icon={Picture} title="No photos yet">
            Meal photos and your PT's plan show here once you send them in the Thread.
        </EmptyPanel>
    );
}

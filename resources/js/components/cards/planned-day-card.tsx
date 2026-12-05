import { SetRow, SetRows } from '@/components/cards/set-row';
import type { PlannedDayCardData } from '@/components/thread/types';
import { setsLabel } from '@/components/plan/types';
import { useUnits } from '@/lib/units';

const weekday = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' });

/** The Planned Day for a Day, answering "What's today?". */
export function PlannedDayCard({ card }: { card: PlannedDayCardData }) {
    const units = useUnits();
    return (
        <section className="flex w-full max-w-md flex-col rounded-[18px] border bg-muted p-1 motion-safe:animate-rise">
            <header className="flex items-center gap-1.5 px-2.5 pt-1.5 pb-2 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <span className="size-1.5 rounded-full bg-muted-foreground" />
                Planned · {weekday.format(new Date(`${card.day}T00:00:00Z`))}
            </header>
            <div className="flex flex-col gap-3 rounded-[14px] border bg-card p-3.5 shadow-xs dark:shadow-none">
                <div className="flex flex-col gap-0.5">
                    <h3 className="font-display text-lg leading-tight font-semibold">{card.planned_day.name}</h3>
                    <p className="text-xs text-muted-foreground">From {card.plan_name}</p>
                </div>
                <SetRows>
                    {card.planned_day.exercises.map((exercise, index) => (
                        <SetRow
                            key={index}
                            exercise={exercise.name}
                            sets={setsLabel(exercise, units)}
                            status="planned"
                        />
                    ))}
                </SetRows>
            </div>
        </section>
    );
}

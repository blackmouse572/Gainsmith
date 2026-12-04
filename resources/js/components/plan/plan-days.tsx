import type { ReactNode } from 'react';

import { SetRow, SetRows } from '@/components/cards/set-row';
import { setsLabel, weekdayShort, type DayOutline } from '@/components/plan/types';
import { useUnits } from '@/lib/units';

/**
 * A plan's Planned Days: the first day open with its SetRows, the rest as one row each. `action` puts a
 * button, such as Edit, at the end of a day's row.
 */
export function PlanDays({ days, action }: { days: DayOutline[]; action?: (day: DayOutline) => ReactNode }) {
    const units = useUnits();
    const [first, ...rest] = days;
    if (!first) return null;

    return (
        <div className="flex flex-col gap-3">
            <div className="flex flex-col gap-2">
                <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                        {weekdayShort(first.weekday)} · {first.name}
                    </span>
                    {action?.(first)}
                </div>
                <SetRows>
                    {first.exercises.map((exercise, index) => (
                        <SetRow
                            key={index}
                            exercise={exercise.name}
                            sets={setsLabel(exercise, units)}
                            status="planned"
                        />
                    ))}
                </SetRows>
            </div>
            {rest.length > 0 && (
                <div className="flex flex-col divide-y rounded-xl border">
                    {rest.map((day) => (
                        <div key={day.id} className="flex items-center justify-between gap-3 px-3.5 py-3">
                            <div className="flex min-w-0 flex-col gap-0.5">
                                <span className="text-sm font-medium">
                                    {weekdayShort(day.weekday)} · {day.name}
                                </span>
                                <span className="truncate text-xs text-muted-foreground">
                                    {day.exercises.map((exercise) => exercise.name).join(', ')}
                                </span>
                            </div>
                            {action?.(day)}
                        </div>
                    ))}
                </div>
            )}
        </div>
    );
}

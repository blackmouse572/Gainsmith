import { formatLoad, type Units, weightUnit, weightValue } from '@/lib/units';

export type Range = 'week' | 'month' | 'quarter';

export type WeightDay = {
    day: string;
    weight_kg: number | null;
    average_kg: number | null;
    target_kg: number | null;
};

export type Weight = {
    days: WeightDay[];
    weigh_ins: number;
    latest_kg: number | null;
    average_kg: number | null;
    week_change_kg: number | null;
    range_change_kg: number | null;
    goal_kg: number | null;
    pace_kg: number | null;
};

export type EatingBar = {
    from: string;
    until: string;
    kcal: number;
    protein_g: number;
    logged_days: number;
    on_target: boolean;
    so_far: boolean;
};

export type Eating = {
    bars: EatingBar[];
    target_kcal: number | null;
    target_protein_g: number | null;
    week: { kcal: number | null; protein_g: number | null; logged_days: number; days_on_target: number };
};

export type TopSet = { day: string; weight_kg: number | null; reps: number; record: boolean };

export type Strength = {
    id: number;
    name: string;
    sessions: TopSet[];
    best: TopSet;
    new_record: boolean;
    last_day: string;
};

export type Progress = {
    range: Range;
    today: string;
    weight: Weight;
    eating: Eating;
    strength: Strength[];
};

/** Weigh-ins it takes before the 7-day average shows, matching `WEIGH_INS_FOR_AN_AVERAGE`. */
export const WEIGH_INS_FOR_AN_AVERAGE = 4;

/** "2026-11-30" as a local date, so it never shifts a day in a negative UTC offset. */
export function localDate(day: string) {
    const [year, month, date] = day.split('-').map(Number);
    return new Date(year, month - 1, date);
}

const shortDay = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' });
const weekday = new Intl.DateTimeFormat('en-GB', { weekday: 'short' });

export function formatDay(day: string, today?: string) {
    return day === today ? 'Today' : shortDay.format(localDate(day));
}

export function formatWeekday(day: string, today?: string) {
    return day === today ? 'Today' : weekday.format(localDate(day));
}

export function formatKcal(value: number) {
    return value.toLocaleString('en-US');
}

export function signedKg(value: number, units: Units) {
    const converted = weightValue(value, units);
    return `${converted > 0 ? '+' : converted < 0 ? '−' : '±'}${Math.abs(converted).toFixed(1)} ${weightUnit(units)}`;
}

export function topSet(set: TopSet, units: Units) {
    return set.weight_kg === null
        ? `${set.reps} reps`
        : `${formatLoad(set.weight_kg, units)} ${weightUnit(units)} × ${set.reps}`;
}

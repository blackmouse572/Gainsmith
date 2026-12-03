/** One exercise's target on a Planned Day; no weight means bodyweight. */
export type ExerciseTarget = {
    name: string;
    sets: number;
    reps: number;
    weight_kg: number | null;
};

export type DayOutline = {
    id: number;
    /** 1 for Monday through 7 for Sunday. */
    weekday: number;
    name: string;
    exercises: ExerciseTarget[];
};

export type PlanOutline = {
    id: number;
    name: string;
    source: 'text' | 'photo';
    confirmed_at: string | null;
    days: DayOutline[];
};

const SHORT = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const LONG = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

export function weekdayShort(weekday: number) {
    return SHORT[weekday - 1] ?? '';
}

/** "Monday, Wednesday, Friday and Saturday." */
export function weekdayList(days: DayOutline[]) {
    const names = days.map((day) => LONG[day.weekday - 1]);
    if (names.length <= 1) return names.join('');

    return `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
}

/** "60×8×4" (weight × reps × sets), or "BW×12×3" for bodyweight. */
export function setsLabel(exercise: ExerciseTarget) {
    const weight =
        exercise.weight_kg === null
            ? 'BW'
            : new Intl.NumberFormat('en', { maximumFractionDigits: 1 }).format(exercise.weight_kg);

    return `${weight}×${exercise.reps}×${exercise.sets}`;
}

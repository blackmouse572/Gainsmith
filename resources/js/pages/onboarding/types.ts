export interface Estimate {
    maintenance_kcal: number;
    surplus_kcal: number;
    calories: number;
    protein_g: number;
    protein_g_per_kg: number;
}

/** The calculated Daily Target and the numbers behind it, from `daily_target::Plan`. */
export interface TargetPlan {
    estimate: Estimate;
    weight_kg: number;
    goal_weight_kg: number;
    age: number;
    height_cm: number;
    training_days: number;
    weekly_gain_kg: number;
}

const KCAL_PER_KG = 7700;

export function weeklyGainKg(plan: TargetPlan, calories: number) {
    return ((calories - plan.estimate.maintenance_kcal) * 7) / KCAL_PER_KG;
}

/** Rounds a weekly pace to the nearest 0.05 kg, as the Member reads it. */
export function roundPace(kgPerWeek: number) {
    return Math.round(kgPerWeek * 20) / 20;
}

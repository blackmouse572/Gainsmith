import { usePage } from '@inertiajs/react';

export type Units = 'metric' | 'imperial' | 'stone';

const POUNDS_PER_KG = 2.2046226218;
const oneDecimal = new Intl.NumberFormat('en', { maximumFractionDigits: 1 });

/** The Member's units from Settings; the app stores kg and cm and converts only for display and typing. */
export function useUnits(): Units {
    const { member } = usePage<{ member?: { units?: Units } | null }>().props;

    return member?.units ?? 'metric';
}

/** Body weight: "62.3 kg", "137.3 lb" or "9 st 11 lb". */
export function formatBodyWeight(kg: number, units: Units) {
    if (units === 'metric') return `${oneDecimal.format(kg)} kg`;
    if (units === 'imperial') return `${oneDecimal.format(kg * POUNDS_PER_KG)} lb`;
    const pounds = Math.round(kg * POUNDS_PER_KG);
    return `${Math.floor(pounds / 14)} st ${pounds % 14} lb`;
}

/** A weight or change as a number in the Member's weight unit (stone Members see pounds for small figures). */
export function weightValue(kg: number, units: Units) {
    return units === 'metric' ? kg : kg * POUNDS_PER_KG;
}

/** "kg" or "lb", for loads, changes and chart axes. */
export function weightUnit(units: Units) {
    return units === 'metric' ? 'kg' : 'lb';
}

/** A load or change with its unit: "80 kg", "176.4 lb"; signed adds "+" to gains. */
export function formatWeight(kg: number, units: Units, { signed = false } = {}) {
    const value = Math.round(weightValue(kg, units) * 10) / 10;
    const sign = signed && value > 0 ? '+' : '';
    return `${sign}${oneDecimal.format(value)} ${weightUnit(units)}`;
}

/** A load as a bare number in the Member's unit, for "80×8". */
export function formatLoad(kg: number, units: Units) {
    return oneDecimal.format(Math.round(weightValue(kg, units) * 10) / 10);
}

/** A typed load back to kg. */
export function loadToKg(value: number, units: Units) {
    return units === 'metric' ? value : Math.round((value / POUNDS_PER_KG) * 100) / 100;
}

/** Height: "172 cm" or "5 ft 8 in". */
export function formatHeight(cm: number, units: Units) {
    if (units === 'metric') return `${Math.round(cm)} cm`;
    const inches = Math.round(cm / 2.54);
    return `${Math.floor(inches / 12)} ft ${inches % 12} in`;
}

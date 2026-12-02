const whole = new Intl.NumberFormat('en');

export function formatNumber(value: number) {
    return whole.format(value);
}

/** A kg figure to one decimal, without a trailing ".0". */
export function formatKg(value: number) {
    return new Intl.NumberFormat('en', { maximumFractionDigits: 1 }).format(value);
}

/** "early March", "mid-April" or "late May", for a date a few weeks or months out. */
export function formatRoughDate(date: Date) {
    const month = date.toLocaleString('en', { month: 'long' });
    const day = date.getDate();

    if (day <= 10) return `early ${month}`;
    if (day <= 20) return `mid-${month}`;
    return `late ${month}`;
}

/** When the Member reaches their goal at `kgPerWeek`, or null when they wouldn't gain. */
export function goalDate(fromKg: number, toKg: number, kgPerWeek: number) {
    if (kgPerWeek <= 0) return null;
    const weeks = (toKg - fromKg) / kgPerWeek;

    return new Date(Date.now() + weeks * 7 * 24 * 60 * 60 * 1000);
}

/** A price in US dollars per 1M tokens: "$3", "$0.28". */
export function formatPrice(value: number) {
    const cents = Number.isInteger(value) ? 0 : 2;
    const amount = new Intl.NumberFormat('en', { minimumFractionDigits: cents, maximumFractionDigits: cents });

    return '$' + amount.format(value);
}

/** "just now", "at 12:41" today, or "on 3 Dec". */
export function formatCheckedAt(iso: string, now = new Date()) {
    const at = new Date(iso);
    const seconds = (now.getTime() - at.getTime()) / 1000;
    if (seconds < 90) return 'just now';
    if (at.toDateString() === now.toDateString()) {
        return `today at ${at.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}`;
    }

    return `on ${at.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}`;
}

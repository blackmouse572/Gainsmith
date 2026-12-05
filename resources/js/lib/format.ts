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

/** The local time now in `timeZone` as a datetime-local value: "2026-12-05T07:30". */
export function localNow(timeZone: string) {
    const parts = Object.fromEntries(
        new Intl.DateTimeFormat('en-GB', {
            timeZone,
            year: 'numeric',
            month: '2-digit',
            day: '2-digit',
            hour: '2-digit',
            minute: '2-digit',
            hourCycle: 'h23',
        })
            .formatToParts(new Date())
            .map((part) => [part.type, part.value]),
    );

    return `${parts.year}-${parts.month}-${parts.day}T${parts.hour}:${parts.minute}`;
}

/** A datetime-local value as the Member reads it: "Thu 4 Dec, 07:30". */
export function formatLocal(value: string) {
    const [date, time] = value.split('T');
    const [year, month, day] = date.split('-').map(Number);
    const label = new Date(Date.UTC(year, month - 1, day)).toLocaleDateString('en-GB', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        timeZone: 'UTC',
    });

    return `${label}, ${time}`;
}

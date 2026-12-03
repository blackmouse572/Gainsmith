import { useEffect, useState } from 'react';

/** Starts at 0 when `animate` is set, then moves to `value`, so NumberFlow rolls a new Card's digits in. */
export function useArrival(value: number, animate: boolean) {
    const [shown, setShown] = useState(animate ? 0 : value);
    useEffect(() => setShown(value), [value]);

    return shown;
}

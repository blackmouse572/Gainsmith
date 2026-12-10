import { useReducedMotion } from 'motion/react';
import { useEffect, useRef, useState } from 'react';

/** The steady pace, in characters a second, and how much faster a backlog drains: 200 waiting runs at 500/s. */
const PACE = 50;
const CATCH_UP = 2.5;

/**
 * Reveals `text` at a steady pace however it arrives, so a reply that lands in bursts still writes itself out evenly.
 * `from` starts the reveal part-way, where an earlier view of the same text left off.
 */
export function useSmoothText(text: string, from = 0) {
    const reduced = useReducedMotion();
    const shown = useRef(Math.min(from, text.length));
    const [length, setLength] = useState(shown.current);

    useEffect(() => {
        if (reduced) return;
        shown.current = Math.min(shown.current, text.length);
        if (shown.current >= text.length) return;

        let frame = 0;
        let last = performance.now();
        let carry = 0;
        const tick = (now: number) => {
            carry += (Math.max(PACE, (text.length - shown.current) * CATCH_UP) * (now - last)) / 1000;
            last = now;
            const step = Math.floor(carry);
            carry -= step;
            shown.current = withWholeCharacter(text, Math.min(text.length, shown.current + step));
            setLength(shown.current);
            if (shown.current < text.length) frame = requestAnimationFrame(tick);
        };
        frame = requestAnimationFrame(tick);

        return () => cancelAnimationFrame(frame);
    }, [text, reduced]);

    const end = reduced ? text.length : Math.min(length, text.length);

    return { text: text.slice(0, end), shown: end, done: end >= text.length };
}

/** Never cut an emoji or other astral character in half. */
function withWholeCharacter(text: string, end: number) {
    const code = text.charCodeAt(end - 1);

    return code >= 0xd800 && code <= 0xdbff ? end + 1 : end;
}

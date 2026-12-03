import { Bell } from '@gravity-ui/icons';
import type { ReactNode } from 'react';

/**
 * A Check-in: a message the app starts on its own at a time the Member set. A bell kicker names it and its time;
 * it arrives with the bubble rise and nothing else.
 */
export function CheckInMessage({ kicker, text, actions }: { kicker: string; text: string; actions?: ReactNode }) {
    return (
        <div className="flex w-full flex-col items-start gap-1.5 motion-safe:animate-rise">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <Bell className="size-3.5" />
                {kicker}
            </span>
            <p className="max-w-[92%] text-base leading-relaxed text-pretty">{text}</p>
            {actions && <div className="flex flex-wrap gap-2 pt-0.5">{actions}</div>}
        </div>
    );
}

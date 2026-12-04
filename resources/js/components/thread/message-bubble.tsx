import { CircleExclamation } from '@gravity-ui/icons';

import { AgentReaction } from '@/components/thread/agent-reaction';
import { cn } from '@/lib/utils';

/** A message in the Thread: the Member's on the right in black iron with its time, the app's as plain text on the left. */
export function MessageBubble({
    from,
    text,
    time,
    reaction = null,
    failed = false,
}: {
    from: 'member' | 'app';
    text: string;
    time?: string;
    /** The agent's reaction, on a Member message. */
    reaction?: string | null;
    failed?: boolean;
}) {
    if (from === 'app') {
        return (
            <div className={cn('max-w-[85%] text-base leading-relaxed text-pretty', failed && 'text-destructive')}>
                {failed && <CircleExclamation className="mr-1.5 inline size-4 align-[-2px]" />}
                {text}
            </div>
        );
    }

    return (
        <div className="flex flex-col items-end gap-1 motion-safe:animate-rise">
            <div className="max-w-[85%] rounded-2xl bg-foreground px-4 py-2.5 text-base whitespace-pre-wrap text-background">
                {text}
            </div>
            <span className="flex items-center gap-1.5 px-1 text-[11px] text-muted-foreground">
                {reaction && <AgentReaction emoji={reaction} />}
                {time}
            </span>
        </div>
    );
}

import { CircleExclamation } from '@gravity-ui/icons';

import { AgentReaction } from '@/components/thread/agent-reaction';
import { MarkdownText } from '@/components/thread/markdown-text';
import { useSmoothText } from '@/hooks/use-smooth-text';

/** A streamed reply, now saved, finishing the reveal its stream started. */
function RevealedText({ text, from }: { text: string; from: number }) {
    const reveal = useSmoothText(text, from);

    return (
        <MarkdownText
            text={reveal.text}
            fadeFrom={from}
            className="max-w-[85%] text-base leading-relaxed text-pretty"
        />
    );
}

/**
 * A message in the Thread: the Member's on the right in black iron with its time, the app's as formatted text on the
 * left. A Member message logged for an earlier time says when.
 */
export function MessageBubble({
    from,
    text,
    time,
    loggedFor,
    reaction = null,
    failed = false,
    revealFrom,
}: {
    from: 'member' | 'app';
    text: string;
    time?: string;
    /** "Thu 4 Dec, 07:30", when the Member logged this for an earlier time. */
    loggedFor?: string;
    /** The agent's reaction, on a Member message. */
    reaction?: string | null;
    failed?: boolean;
    /** On an app reply that was streamed here: how much of it the stream had revealed, so the reveal carries on. */
    revealFrom?: number;
}) {
    if (from === 'app') {
        return failed ? (
            <div className="max-w-[85%] text-base leading-relaxed text-pretty text-destructive">
                <CircleExclamation className="mr-1.5 inline size-4 align-[-2px]" />
                {text}
            </div>
        ) : revealFrom !== undefined ? (
            <RevealedText text={text} from={revealFrom} />
        ) : (
            <MarkdownText text={text} className="max-w-[85%] text-base leading-relaxed text-pretty" />
        );
    }

    return (
        <div className="flex flex-col items-end gap-1 motion-safe:animate-rise">
            <div className="max-w-[85%] rounded-2xl bg-foreground px-4 py-2.5 text-base whitespace-pre-wrap text-background">
                {text}
            </div>
            <span className="flex items-center gap-1.5 px-1 text-[11px] text-muted-foreground">
                {reaction && <AgentReaction emoji={reaction} />}
                {loggedFor && <span className="font-medium text-foreground">For {loggedFor} ·</span>}
                {time}
            </span>
        </div>
    );
}

import { ArrowRotateLeft, FaceSmile, StopFill } from '@gravity-ui/icons';
import { useState } from 'react';

import { cn } from '@/lib/utils';

const action =
    'inline-flex h-7 items-center gap-1 rounded-md px-1.5 text-xs text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground disabled:pointer-events-none disabled:opacity-50';

/**
 * The row under a reply: the Member's reaction, a picker to react with an emoji and, where the reply can run
 * again, Retry. On a pointer screen the buttons show on hover, unless the reply failed; on touch they stay visible.
 */
export function ReplyActions({
    reaction,
    reactions,
    onReact,
    onRetry,
    failed = false,
    busy = false,
}: {
    reaction: string | null;
    reactions: string[];
    onReact: (emoji: string | null) => void;
    onRetry?: () => void;
    failed?: boolean;
    busy?: boolean;
}) {
    const [picking, setPicking] = useState(false);

    return (
        <div className="group/actions -mt-2 flex flex-wrap items-center gap-1">
            {reaction && (
                <button
                    type="button"
                    aria-label={`Remove your ${reaction} reaction`}
                    onClick={() => onReact(null)}
                    className="inline-flex h-7 items-center rounded-full border bg-card px-2 text-sm"
                >
                    {reaction}
                </button>
            )}
            {picking ? (
                <div
                    role="group"
                    aria-label="React"
                    className="inline-flex items-center rounded-full border bg-card p-0.5"
                >
                    {reactions.map((emoji) => (
                        <button
                            key={emoji}
                            type="button"
                            aria-pressed={emoji === reaction}
                            onClick={() => {
                                onReact(emoji === reaction ? null : emoji);
                                setPicking(false);
                            }}
                            className={cn(
                                'grid size-7 place-items-center rounded-full text-base transition-transform hover:scale-110',
                                emoji === reaction && 'bg-secondary',
                            )}
                        >
                            {emoji}
                        </button>
                    ))}
                </div>
            ) : (
                <div
                    className={cn(
                        'flex items-center gap-0.5 transition-opacity',
                        !failed &&
                            '[@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-hover/reply:opacity-100 [@media(hover:hover)]:focus-within:opacity-100',
                    )}
                >
                    <button type="button" aria-label="React" className={action} onClick={() => setPicking(true)}>
                        <FaceSmile className="size-3.5" />
                    </button>
                    {onRetry && (
                        <button type="button" className={action} disabled={busy} onClick={onRetry}>
                            <ArrowRotateLeft className="size-3.5" />
                            Retry
                        </button>
                    )}
                </div>
            )}
        </div>
    );
}

/** Shown where a reply would be when the Member stopped it, with Retry to run it again. */
export function StoppedNote({ onRetry, busy = false }: { onRetry: () => void; busy?: boolean }) {
    return (
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
            <span className="inline-flex items-center gap-1.5">
                <StopFill className="size-3" />
                You stopped this reply.
            </span>
            <button type="button" className={action} disabled={busy} onClick={onRetry}>
                <ArrowRotateLeft className="size-3.5" />
                Retry
            </button>
        </div>
    );
}

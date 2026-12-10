import { AgentReaction } from '@/components/thread/agent-reaction';
import { ShimmeringText } from '@/components/ui/shimmering-text';
import { cn } from '@/lib/utils';

export type PhotoState = 'uploading' | 'analysing' | 'sent';

const RING = 2 * Math.PI * 15;

/**
 * A Member message that carries a photo, right-aligned like a member MessageBubble (D3 PhotoMessage).
 * Uploading shows a scrim with a plate-red progress ring; analysing sweeps a light across the photo while the
 * app reads it; sent is plain, with the time. An optional caption sits under the photo.
 */
export function PhotoMessage({
    state,
    image,
    progress = 0,
    caption,
    time,
    reaction = null,
}: {
    state: PhotoState;
    image: string | null;
    progress?: number;
    caption?: string;
    time?: string;
    /** The agent's reaction, once it read the photo. */
    reaction?: string | null;
}) {
    return (
        <div className="flex flex-col items-end gap-1 motion-safe:animate-rise">
            <figure className="relative h-42 w-60 overflow-hidden rounded-2xl rounded-br-md border bg-muted">
                {image ? (
                    <img src={image} alt="Photo you sent" className="size-full object-cover" />
                ) : (
                    <span className="grid size-full place-items-center px-4 text-center text-xs text-muted-foreground">
                        Photo deleted with its Meal
                    </span>
                )}
                {state === 'uploading' && (
                    <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-black/50">
                        <svg viewBox="0 0 36 36" className="size-9 -rotate-90" aria-hidden>
                            <circle cx="18" cy="18" r="15" className="fill-none stroke-white/30 stroke-3" />
                            <circle
                                cx="18"
                                cy="18"
                                r="15"
                                className="fill-none stroke-plate stroke-3 transition-[stroke-dashoffset]"
                                strokeLinecap="round"
                                strokeDasharray={RING}
                                strokeDashoffset={RING * (1 - progress / 100)}
                            />
                        </svg>
                        <span className="text-xs font-medium text-white">Uploading · {Math.round(progress)}%</span>
                    </div>
                )}
                {state === 'analysing' && (
                    <div
                        aria-hidden
                        className="absolute inset-y-0 left-0 w-[45%] animate-sweep bg-linear-to-r from-transparent via-white/55 to-transparent motion-reduce:hidden"
                    />
                )}
            </figure>
            {caption && (
                <div className="max-w-[78%] rounded-2xl rounded-tr-md rounded-br-md bg-foreground px-3.5 py-2.5 text-base whitespace-pre-wrap text-background">
                    {caption}
                </div>
            )}
            <span className={cn('flex items-center gap-1.5 px-1 text-[11px] text-muted-foreground')}>
                {reaction && <AgentReaction emoji={reaction} />}
                {state === 'uploading' ? (
                    <ShimmeringText text="Sending…" />
                ) : state === 'analysing' ? (
                    <ShimmeringText text="Reading your photo…" />
                ) : (
                    time
                )}
            </span>
        </div>
    );
}

import { MarkdownText } from '@/components/thread/markdown-text';
import { Orb } from '@/components/ui/orb';
import { ShimmeringText } from '@/components/ui/shimmering-text';
import { useSmoothText } from '@/hooks/use-smooth-text';
import { useEffect } from 'react';

/**
 * The app's reply while it is written: a status line naming the job, then the text so far, revealed at a steady pace
 * with a plate-red caret. `onShown` hears how far the reveal got, so the saved reply can carry on from there.
 */
export function StreamingText({
    status,
    text,
    onShown,
}: {
    status: string;
    text: string;
    onShown?: (length: number) => void;
}) {
    const reveal = useSmoothText(text);

    useEffect(() => onShown?.(reveal.shown), [onShown, reveal.shown]);

    return (
        <div className="flex max-w-[85%] flex-col gap-1.5" aria-live="polite">
            <span className="inline-flex items-center gap-1.5 text-xs">
                <Orb className="size-4 text-plate" />
                <ShimmeringText text={status} />
            </span>
            {reveal.text && (
                <div className="text-base leading-relaxed">
                    <MarkdownText text={reveal.text} fadeFrom={0} />
                    <span className="mt-1 inline-block h-[1.1em] w-0.5 animate-pulse bg-plate" />
                </div>
            )}
        </div>
    );
}

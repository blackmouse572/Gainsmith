import { MarkdownText } from '@/components/thread/markdown-text';

/** The app's reply while it is written: the text so far, a plate-red caret and a status line naming the job. */
export function StreamingText({ status, text }: { status: string; text: string }) {
    return (
        <div className="flex max-w-[85%] flex-col gap-1.5" aria-live="polite">
            <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
                <span className="size-1.5 animate-pulse rounded-full bg-plate" />
                {status}
            </span>
            {text && (
                <div className="text-base leading-relaxed">
                    <MarkdownText text={text} />
                    <span className="mt-1 inline-block h-[1.1em] w-0.5 animate-pulse bg-plate" />
                </div>
            )}
        </div>
    );
}

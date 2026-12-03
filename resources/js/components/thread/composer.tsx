import { ArrowUp, Calendar, Cpu } from '@gravity-ui/icons';
import { type FormEvent, type KeyboardEvent, useState } from 'react';

import { cn } from '@/lib/utils';

/**
 * The Thread composer: a raised box with the message field and send, on a muted tray that says which Day the
 * log goes to and which model replies.
 */
export function Composer({
    model,
    sending,
    error,
    onSend,
}: {
    model: string | null;
    sending: boolean;
    error?: string;
    onSend: (text: string) => void;
}) {
    const [text, setText] = useState('');
    const ready = text.trim() !== '' && !sending;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (!ready) return;
        onSend(text.trim());
        setText('');
    };

    const sendOnEnter = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            submit(event);
        }
    };

    return (
        <form onSubmit={submit} className="w-full rounded-[18px] border bg-muted">
            <div className="-mx-px -mt-px rounded-[18px] border bg-card py-2 pr-2.5 pl-3.5 shadow-[0_1px_2px_rgba(0,0,0,.04),0_6px_16px_-8px_rgba(0,0,0,.12)]">
                <label htmlFor="message" className="sr-only">
                    Message
                </label>
                <div className="flex items-end gap-2">
                    <textarea
                        id="message"
                        name="text"
                        rows={1}
                        value={text}
                        maxLength={2000}
                        onChange={(event) => setText(event.target.value)}
                        onKeyDown={sendOnEnter}
                        placeholder="Log a meal, weight or set…"
                        className="field-sizing-content max-h-40 min-h-10 flex-1 resize-none bg-transparent py-2 text-base outline-none placeholder:text-muted-foreground sm:text-sm"
                    />
                    <button
                        type="submit"
                        aria-label="Send"
                        disabled={!ready}
                        className={cn(
                            'mb-1.5 grid size-8 shrink-0 place-items-center rounded-full transition-colors',
                            ready
                                ? 'bg-primary text-primary-foreground shadow-[inset_0_1px_0_rgba(255,255,255,.18),0_1px_2px_rgba(0,0,0,.2)]'
                                : 'bg-secondary text-muted-foreground',
                        )}
                    >
                        <ArrowUp className="size-4" />
                    </button>
                </div>
            </div>
            <div className="flex h-9 items-center justify-between gap-3 px-3.5 text-xs text-muted-foreground">
                <span className="inline-flex items-center gap-1.5 font-medium text-foreground">
                    <Calendar className="size-3.5" />
                    Logging for today
                </span>
                {error ? (
                    <span className="truncate text-destructive">{error}</span>
                ) : (
                    model && (
                        <span className="inline-flex min-w-0 items-center gap-1.5">
                            <Cpu className="size-3.5 shrink-0" />
                            <span className="truncate">{model}</span>
                        </span>
                    )
                )}
            </div>
        </form>
    );
}

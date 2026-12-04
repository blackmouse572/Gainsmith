import { ArrowUp, Calendar, Camera, Cpu, StopFill, Xmark } from '@gravity-ui/icons';
import { type ChangeEvent, type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { cn } from '@/lib/utils';

/**
 * The Thread composer: a raised box with an attached photo, the message field, the photo button and send, on a
 * muted tray that says which Day the log goes to and which model replies. With a photo, the text is its caption.
 * While the agent works, an empty composer's send button is Stop, and a typed message steers the reply.
 */
export function Composer({
    model,
    sending,
    working = false,
    error,
    onSend,
    onStop,
}: {
    model: string | null;
    sending: boolean;
    working?: boolean;
    error?: string;
    onSend: (text: string, photo?: File) => void;
    onStop?: () => void;
}) {
    const [text, setText] = useState('');
    const [photo, setPhoto] = useState<File>();
    const preview = usePreview(photo);
    const picker = useRef<HTMLInputElement>(null);
    const ready = (text.trim() !== '' || photo !== undefined) && !sending;
    const stoppable = working && !ready && !sending && onStop !== undefined;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (stoppable && event?.type === 'submit') return onStop();
        if (!ready) return;
        onSend(text.trim(), photo);
        setText('');
        setPhoto(undefined);
    };

    const attach = (event: ChangeEvent<HTMLInputElement>) => {
        const file = event.target.files?.[0];
        if (file) setPhoto(file);
        event.target.value = '';
    };

    const sendOnEnter = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            submit(event);
        }
    };

    return (
        <form onSubmit={submit} className="w-full rounded-[18px] border bg-muted">
            <div className="-mx-px -mt-px rounded-[18px] border bg-card py-2 pr-2.5 pl-3.5 shadow-[0_1px_2px_rgba(0,0,0,.04),0_6px_16px_-8px_rgba(0,0,0,.12)]">
                {preview && (
                    <div className="relative mt-1 mb-1 w-fit">
                        <img src={preview} alt="Photo to send" className="size-14 rounded-lg border object-cover" />
                        <button
                            type="button"
                            aria-label="Remove photo"
                            onClick={() => setPhoto(undefined)}
                            className="absolute -top-1.5 -right-1.5 grid size-5 place-items-center rounded-full bg-foreground text-background"
                        >
                            <Xmark className="size-3" />
                        </button>
                    </div>
                )}
                <label htmlFor="message" className="sr-only">
                    Message
                </label>
                <input
                    ref={picker}
                    type="file"
                    accept="image/*"
                    className="sr-only"
                    tabIndex={-1}
                    aria-hidden
                    onChange={attach}
                />
                <div className="flex items-end gap-2">
                    <button
                        type="button"
                        aria-label="Add a photo"
                        disabled={sending}
                        onClick={() => picker.current?.click()}
                        className="mb-1.5 -ml-1 grid size-8 shrink-0 place-items-center rounded-full text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                    >
                        <Camera className="size-4" />
                    </button>
                    <textarea
                        id="message"
                        name="text"
                        rows={1}
                        value={text}
                        maxLength={2000}
                        onChange={(event) => setText(event.target.value)}
                        onKeyDown={sendOnEnter}
                        placeholder={
                            photo
                                ? 'Add a note, like "ate about 3/4"…'
                                : working
                                  ? 'Add to this, or change what you asked…'
                                  : 'Log a meal, weight or set…'
                        }
                        className="field-sizing-content max-h-40 min-h-10 flex-1 resize-none bg-transparent py-2 text-base outline-none placeholder:text-muted-foreground sm:text-sm"
                    />
                    <button
                        type="submit"
                        aria-label={stoppable ? 'Stop' : 'Send'}
                        disabled={!ready && !stoppable}
                        className={cn(
                            'mb-1.5 grid size-8 shrink-0 place-items-center rounded-full transition-colors',
                            ready || stoppable
                                ? 'bg-primary text-primary-foreground shadow-[inset_0_1px_0_rgba(255,255,255,.18),0_1px_2px_rgba(0,0,0,.2)]'
                                : 'bg-secondary text-muted-foreground',
                        )}
                    >
                        {stoppable ? <StopFill className="size-3.5" /> : <ArrowUp className="size-4" />}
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

/** An object URL for the attached photo, released when it changes. */
function usePreview(photo?: File) {
    const [url, setUrl] = useState<string>();

    useEffect(() => {
        if (!photo) return setUrl(undefined);
        const next = URL.createObjectURL(photo);
        setUrl(next);
        return () => URL.revokeObjectURL(next);
    }, [photo]);

    return url;
}

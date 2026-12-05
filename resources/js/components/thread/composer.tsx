import { ArrowUp, Calendar, Camera, ChevronDown, Cpu, StopFill, Xmark } from '@gravity-ui/icons';
import { type ChangeEvent, type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverDescription, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import { formatLocal, localNow } from '@/lib/format';
import { cn } from '@/lib/utils';

/**
 * The Thread composer: a raised box with an attached photo, the message field, the photo button and send, on a
 * muted tray that says which Day the log goes to and which model replies. With a photo, the text is its caption.
 * While the agent works, an empty composer's send button is Stop, and a typed message steers the reply. The Day on
 * the tray opens a picker to log the next message for an earlier time.
 */
export function Composer({
    model,
    timeZone,
    earliest,
    sending,
    working = false,
    error,
    onSend,
    onStop,
}: {
    model: string | null;
    timeZone: string;
    /** The earliest local time an Entry may be logged for. */
    earliest: string;
    sending: boolean;
    working?: boolean;
    error?: string;
    onSend: (text: string, photo?: File, loggedAt?: string) => void;
    onStop?: () => void;
}) {
    const [text, setText] = useState('');
    const [photo, setPhoto] = useState<File>();
    const [loggedAt, setLoggedAt] = useState<string>();
    const preview = usePreview(photo);
    const picker = useRef<HTMLInputElement>(null);
    const ready = (text.trim() !== '' || photo !== undefined) && !sending;
    const stoppable = working && !ready && !sending && onStop !== undefined && loggedAt === undefined;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (stoppable && event?.type === 'submit') return onStop();
        if (!ready) return;
        onSend(text.trim(), photo, loggedAt);
        setText('');
        setPhoto(undefined);
        setLoggedAt(undefined);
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
                <WhenPicker timeZone={timeZone} earliest={earliest} value={loggedAt} onChange={setLoggedAt} />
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

/** "Logging for today", or the earlier time picked, which opens a picker for the Day and time. */
function WhenPicker({
    timeZone,
    earliest,
    value,
    onChange,
}: {
    timeZone: string;
    earliest: string;
    value?: string;
    onChange: (value?: string) => void;
}) {
    const [open, setOpen] = useState(false);
    const [draft, setDraft] = useState('');
    const now = localNow(timeZone);

    return (
        <Popover
            open={open}
            onOpenChange={(next) => {
                if (next) setDraft(value ?? now);
                setOpen(next);
            }}
        >
            <PopoverTrigger
                className={cn(
                    'inline-flex items-center gap-1.5 rounded-md font-medium text-foreground outline-none hover:text-foreground/80 focus-visible:ring-2 focus-visible:ring-ring/50',
                    value && 'text-plate hover:text-plate/80',
                )}
            >
                <Calendar className="size-3.5" />
                {value ? `Logging for ${formatLocal(value)}` : 'Logging for today'}
                <ChevronDown className="size-3" />
            </PopoverTrigger>
            <PopoverContent side="top" align="start">
                <div className="flex flex-col gap-0.5">
                    <PopoverTitle>Log for an earlier time</PopoverTitle>
                    <PopoverDescription>
                        Your next message logs for this Day and time, up to 30 days back.
                    </PopoverDescription>
                </div>
                <label htmlFor="logged-at" className="sr-only">
                    Day and time
                </label>
                <Input
                    id="logged-at"
                    type="datetime-local"
                    value={draft}
                    min={earliest}
                    max={now}
                    onChange={(event) => setDraft(event.target.value)}
                />
                <div className="flex justify-end gap-2">
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                            onChange(undefined);
                            setOpen(false);
                        }}
                    >
                        Now
                    </Button>
                    <Button
                        size="sm"
                        disabled={!draft || draft < earliest || draft > now}
                        onClick={() => {
                            onChange(draft === now ? undefined : draft);
                            setOpen(false);
                        }}
                    >
                        Use this time
                    </Button>
                </div>
            </PopoverContent>
        </Popover>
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

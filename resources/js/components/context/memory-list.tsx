import { Form, router } from '@inertiajs/react';
import { Check, TrashBin } from '@gravity-ui/icons';
import { useState } from 'react';

import { MEMORY_MAX_LENGTH, type Memory, memoryMeta } from '@/components/context/types';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** What the editor has open: one Memory by id, a new one, or nothing. One at a time, so errors stay with it. */
export type Editing = number | 'new' | null;

/**
 * The Member's Memories as one grouped block. Edit opens the row in place with Delete, Cancel and Save,
 * the same on the page and in the WorkPanel.
 */
export function MemoryList({
    memories,
    editing,
    onEditingChange,
    limit,
}: {
    memories: Memory[];
    editing: Editing;
    onEditingChange: (editing: Editing) => void;
    limit?: number;
}) {
    const shown = limit === undefined ? memories : memories.slice(0, limit);
    const close = () => onEditingChange(null);

    if (shown.length === 0 && editing !== 'new') return null;

    return (
        <div className="flex flex-col divide-y overflow-hidden rounded-xl border bg-card">
            {editing === 'new' && <MemoryEditor onClose={close} />}
            {shown.map((memory) =>
                editing === memory.id ? (
                    <MemoryEditor key={memory.id} memory={memory} onClose={close} />
                ) : (
                    <div key={memory.id} className="flex items-center justify-between gap-3 py-3 pr-3 pl-3.5">
                        <div className="flex min-w-0 flex-col gap-0.5">
                            <span className="text-sm font-medium break-words">{memory.text}</span>
                            <span className="text-xs text-muted-foreground">{memoryMeta(memory)}</span>
                        </div>
                        <Button
                            variant="secondary"
                            size="sm"
                            className="rounded-full"
                            aria-label={`Edit "${memory.text}"`}
                            onClick={() => onEditingChange(memory.id)}
                        >
                            Edit
                        </Button>
                    </div>
                ),
            )}
        </div>
    );
}

function MemoryEditor({ memory, onClose }: { memory?: Memory; onClose: () => void }) {
    const [text, setText] = useState(memory?.text ?? '');
    const [deleting, setDeleting] = useState(false);
    const inputId = memory ? `memory-${memory.id}` : 'memory-new';

    const destroy = (memory: Memory) =>
        router.delete(`/memories/${memory.id}`, {
            preserveScroll: true,
            onStart: () => setDeleting(true),
            onFinish: () => setDeleting(false),
            onSuccess: onClose,
        });

    return (
        <Form
            action={memory ? `/memories/${memory.id}` : '/memories'}
            method={memory ? 'put' : 'post'}
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            className="flex flex-col gap-2.5 bg-card p-3.5"
        >
            {({ errors, processing }) => (
                <>
                    <label htmlFor={inputId} className="text-sm font-medium">
                        {memory ? 'Memory' : 'New memory'}
                    </label>
                    <div className="relative">
                        <Input
                            id={inputId}
                            name="text"
                            value={text}
                            onChange={(event) => setText(event.target.value)}
                            maxLength={MEMORY_MAX_LENGTH}
                            autoFocus
                            placeholder="I don't eat beef"
                            aria-invalid={errors.text ? true : undefined}
                            onKeyDown={(event) => event.key === 'Escape' && onClose()}
                            className="h-11 rounded-full bg-card pr-20 pl-4 text-base md:text-base dark:bg-card"
                        />
                        <span className="pointer-events-none absolute inset-y-0 right-4 flex items-center text-sm text-muted-foreground tabular-nums">
                            {text.length} / {MEMORY_MAX_LENGTH}
                        </span>
                    </div>
                    {errors.text ? (
                        <p className="text-xs text-destructive">{errors.text}</p>
                    ) : (
                        memory && <p className="text-xs text-muted-foreground">{memoryMeta(memory)}</p>
                    )}
                    <div className="flex items-center gap-2">
                        {memory && (
                            <Button
                                type="button"
                                variant="destructive"
                                size="sm"
                                disabled={deleting}
                                onClick={() => destroy(memory)}
                            >
                                <TrashBin />
                                Delete
                            </Button>
                        )}
                        <Button type="button" variant="ghost" size="sm" className="ml-auto" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" size="sm" disabled={processing || text.trim() === ''}>
                            <Check />
                            Save
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

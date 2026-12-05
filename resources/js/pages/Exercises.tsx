import { Form, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { EmptyState } from '@/components/app/empty-state';
import { ItemGroup } from '@/components/app/list-row';
import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { NativeSelect } from '@/components/ui/native-select';
import { AppLayout } from '@/layouts/app-layout';

type Exercise = {
    id: number;
    name: string;
    aliases: string[];
    sets: number;
    last_day: string | null;
};

const dayFormat = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short' });

export default function Exercises({ exercises }: { exercises: Exercise[] }) {
    const { url } = usePage();
    const [editing, setEditing] = useState(
        () => Number(new URLSearchParams(url.split('?')[1]).get('edit')) || undefined,
    );

    return (
        <AppLayout title="Exercises" subtitle={exercises.length ? plural(exercises.length, 'Exercise') : undefined}>
            {exercises.length === 0 ? (
                <EmptyState title="Your Exercises appear as you log">
                    Tell the Thread what you trained, like "bench 80x8x3" or just "đẩy ngực, kéo xô". Each movement
                    becomes an Exercise you can rename or merge here.
                </EmptyState>
            ) : (
                <div className="mx-auto flex max-w-2xl flex-col gap-4 px-4 py-6">
                    <p className="text-sm text-pretty text-muted-foreground">
                        Every way you write a movement points to one Exercise, so "bench" and "đẩy ngực" can share a
                        history. Merge two that are the same lift and all their sets move to the one you keep.
                    </p>
                    <ItemGroup>
                        {exercises.map((exercise) => (
                            <ExerciseRow
                                key={exercise.id}
                                exercise={exercise}
                                others={exercises.filter((other) => other.id !== exercise.id)}
                                editing={editing === exercise.id}
                                onEdit={(open) => setEditing(open ? exercise.id : undefined)}
                            />
                        ))}
                    </ItemGroup>
                </div>
            )}
        </AppLayout>
    );
}

function ExerciseRow({
    exercise,
    others,
    editing,
    onEdit,
}: {
    exercise: Exercise;
    others: Exercise[];
    editing: boolean;
    onEdit: (open: boolean) => void;
}) {
    const aliases = exercise.aliases.filter((alias) => alias !== exercise.name.toLowerCase());
    const meta = [
        plural(exercise.sets, 'set'),
        exercise.last_day && `last ${dayFormat.format(new Date(exercise.last_day))}`,
        aliases.length > 0 && `also "${aliases.join('", "')}"`,
    ].filter(Boolean);

    return (
        <div data-slot="list-row" className="flex flex-col gap-3 rounded-xl border bg-card py-[11px] pr-3 pl-3.5">
            <div className="flex items-center justify-between gap-3">
                <div className="flex min-w-0 flex-col gap-0.5">
                    <span className="text-sm font-medium">{exercise.name}</span>
                    <span className="truncate text-xs text-muted-foreground">{meta.join(' · ')}</span>
                </div>
                <Button variant="ghost" size="sm" aria-expanded={editing} onClick={() => onEdit(!editing)}>
                    {editing ? 'Done' : 'Edit'}
                </Button>
            </div>

            {editing && (
                <div className="flex flex-col gap-4 border-t pt-3">
                    <Form
                        action={`/exercises/${exercise.id}`}
                        method="put"
                        options={{ preserveScroll: true }}
                        onSuccess={() => onEdit(false)}
                        className="flex items-end gap-2"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Name"
                                    name="name"
                                    defaultValue={exercise.name}
                                    maxLength={60}
                                    error={errors.name}
                                />
                                <Button type="submit" variant="outline" disabled={processing} className="h-11">
                                    Rename
                                </Button>
                            </>
                        )}
                    </Form>

                    {others.length > 0 && <MergeForm exercise={exercise} others={others} />}
                </div>
            )}
        </div>
    );
}

function MergeForm({ exercise, others }: { exercise: Exercise; others: Exercise[] }) {
    const [into, setInto] = useState<number>();
    const survivor = others.find((other) => other.id === into);

    return (
        <Form
            action={`/exercises/${exercise.id}/merge`}
            method="post"
            options={{ preserveScroll: true }}
            className="flex flex-col gap-2"
        >
            {({ errors, processing }) => (
                <>
                    <label htmlFor={`merge-${exercise.id}`} className="text-sm font-medium">
                        Same lift as
                    </label>
                    <div className="flex flex-wrap items-center gap-2">
                        <NativeSelect
                            id={`merge-${exercise.id}`}
                            name="into"
                            value={into ?? ''}
                            onChange={(event) => setInto(Number(event.target.value) || undefined)}
                            aria-invalid={errors.into ? true : undefined}
                            className="min-w-48"
                        >
                            <option value="">Pick an Exercise</option>
                            {others.map((other) => (
                                <option key={other.id} value={other.id}>
                                    {other.name}
                                </option>
                            ))}
                        </NativeSelect>
                        <Button type="submit" size="sm" disabled={!survivor || processing}>
                            Merge
                        </Button>
                    </div>
                    {errors.into ? (
                        <p className="text-xs text-destructive">{errors.into}</p>
                    ) : (
                        <p className="text-xs text-muted-foreground">
                            {survivor
                                ? `${plural(exercise.sets, 'set')} of ${exercise.name} move to ${survivor.name}, and "${exercise.name}" keeps working as a name for it. This can't be undone.`
                                : 'Merging keeps one Exercise with all the sets of both.'}
                        </p>
                    )}
                </>
            )}
        </Form>
    );
}

function plural(count: number, noun: string) {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

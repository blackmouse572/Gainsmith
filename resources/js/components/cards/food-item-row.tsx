import { Pencil } from '@gravity-ui/icons';
import { useForm } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import type { FoodItem } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';

const number = new Intl.NumberFormat('en', { maximumFractionDigits: 1 });

/** One Food Item in a Meal Card: name, amount, kcal and protein, with Edit. Rows stack into one grouped block. */
export function FoodItemRow({
    item,
    editable,
    editing,
    onEdit,
    onDone,
}: {
    item: FoodItem;
    editable: boolean;
    editing: boolean;
    onEdit: () => void;
    onDone: () => void;
}) {
    return (
        <li className="border-b bg-muted first:rounded-t-[10px] last:rounded-b-[10px] last:border-b-0">
            {editing ? (
                <EditFoodItem item={item} onDone={onDone} />
            ) : (
                <FoodItemLine item={item}>
                    {editable && (
                        <Button
                            variant="outline"
                            size="icon-sm"
                            className="size-7 bg-card"
                            aria-label={`Edit ${item.name}`}
                            onClick={onEdit}
                        >
                            <Pencil className="size-3.5" />
                        </Button>
                    )}
                </FoodItemLine>
            )}
        </li>
    );
}

/** A Food Item's name, amount, kcal and protein, with an action at the end: Edit on a Meal, Log it on a Suggestion. */
export function FoodItemLine({
    item,
    children,
}: {
    item: Pick<FoodItem, 'name' | 'amount' | 'calories' | 'protein_g'> & { low_confidence?: boolean };
    children?: ReactNode;
}) {
    return (
        <div className="flex items-center gap-3 py-2 pr-2 pl-3">
            <div className="flex min-w-0 flex-1 flex-col gap-px">
                <span className="line-clamp-2 text-sm font-medium break-words">{item.name}</span>
                {(item.amount || item.low_confidence) && (
                    <span className="truncate text-xs text-muted-foreground">
                        {item.amount}
                        {item.low_confidence && (
                            <span className="text-warning">{item.amount ? ' · best guess' : 'Best guess'}</span>
                        )}
                    </span>
                )}
            </div>
            <div className="flex shrink-0 flex-col items-end gap-px whitespace-nowrap tabular-nums">
                <span className="text-sm font-semibold">
                    {number.format(item.calories)}
                    <span className="text-xs font-normal text-muted-foreground"> kcal</span>
                </span>
                <span className="text-xs text-muted-foreground">{number.format(item.protein_g)} g protein</span>
            </div>
            {children}
        </div>
    );
}

function EditFoodItem({ item, onDone }: { item: FoodItem; onDone: () => void }) {
    const form = useForm({
        name: item.name,
        amount: item.amount,
        calories: String(item.calories),
        protein_g: String(item.protein_g),
    });

    const save = (event: FormEvent) => {
        event.preventDefault();
        form.put(`/food-items/${item.id}`, { preserveScroll: true, only: ['messages', 'today'], onSuccess: onDone });
    };

    return (
        <form onSubmit={save} className="flex flex-col gap-2 p-2.5" aria-label={`Edit ${item.name}`}>
            <div className="grid grid-cols-2 gap-2">
                <Field label="Food" error={form.errors.name} className="col-span-2">
                    <Input value={form.data.name} onChange={(event) => form.setData('name', event.target.value)} />
                </Field>
                <Field label="Amount" error={form.errors.amount} className="col-span-2">
                    <Input
                        value={form.data.amount}
                        placeholder="half a plate"
                        onChange={(event) => form.setData('amount', event.target.value)}
                    />
                </Field>
                <Field label="kcal" error={form.errors.calories}>
                    <Input
                        inputMode="numeric"
                        value={form.data.calories}
                        onChange={(event) => form.setData('calories', event.target.value)}
                    />
                </Field>
                <Field label="Protein (g)" error={form.errors.protein_g}>
                    <Input
                        inputMode="decimal"
                        value={form.data.protein_g}
                        onChange={(event) => form.setData('protein_g', event.target.value)}
                    />
                </Field>
            </div>
            <div className="flex justify-end gap-2">
                <Button type="button" variant="ghost" size="sm" onClick={onDone}>
                    Cancel
                </Button>
                <Button type="submit" size="sm" disabled={form.processing}>
                    Save
                </Button>
            </div>
        </form>
    );
}

function Field({
    label,
    error,
    className,
    children,
}: {
    label: string;
    error?: string;
    className?: string;
    children: React.ReactNode;
}) {
    return (
        <label className={cn('flex flex-col gap-1 text-xs text-muted-foreground', className)}>
            {label}
            {children}
            {error && <span className="text-destructive">{error}</span>}
        </label>
    );
}

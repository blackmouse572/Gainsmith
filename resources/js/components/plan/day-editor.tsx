import { Plus, TrashBin } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import { weekdayShort, type DayOutline, type ExerciseTarget } from '@/components/plan/types';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { formatLoad, loadToKg, type Units, useUnits, weightUnit } from '@/lib/units';

type Row = { name: string; sets: string; reps: string; weight_kg: string };

/** The weight field holds the Member's unit; it goes back to kg on save. */
const toRow = (exercise: ExerciseTarget, units: Units): Row => ({
    name: exercise.name,
    sets: String(exercise.sets),
    reps: String(exercise.reps),
    weight_kg: exercise.weight_kg === null ? '' : formatLoad(exercise.weight_kg, units).replace(/,/g, ''),
});

/** Fixes one Planned Day before the plan is saved: its name and each exercise's sets, reps and weight. */
export function DayEditor({ day, onDone }: { day: DayOutline; onDone: () => void }) {
    const [name, setName] = useState(day.name);
    const units = useUnits();
    const [rows, setRows] = useState(() => day.exercises.map((exercise) => toRow(exercise, units)));
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [saving, setSaving] = useState(false);

    const change = (index: number, field: keyof Row, value: string) =>
        setRows((current) => current.map((row, at) => (at === index ? { ...row, [field]: value } : row)));

    const save = () =>
        router.put(
            `/planned-days/${day.id}`,
            {
                name,
                exercises: rows.map((row) => ({
                    name: row.name,
                    sets: Number(row.sets),
                    reps: Number(row.reps),
                    weight_kg:
                        row.weight_kg.trim() === '' ? null : loadToKg(Number(row.weight_kg.replace(',', '.')), units),
                })),
            },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
                onSuccess: onDone,
                onError: setErrors,
                onFinish: () => setSaving(false),
            },
        );

    const firstError = Object.values(errors)[0];

    return (
        <div className="flex flex-col gap-3 rounded-xl border bg-card p-3">
            <label className="flex items-center gap-2">
                <span className="w-9 flex-none text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                    {weekdayShort(day.weekday)}
                </span>
                <Input aria-label="Day name" value={name} onChange={(event) => setName(event.target.value)} />
            </label>
            <div className="flex flex-col gap-2.5">
                {rows.map((row, index) => (
                    <Fields
                        key={index}
                        row={row}
                        units={units}
                        onChange={(field, value) => change(index, field, value)}
                        onRemove={
                            rows.length > 1
                                ? () => setRows((current) => current.filter((_, at) => at !== index))
                                : undefined
                        }
                    />
                ))}
            </div>
            {firstError && <p className="text-xs text-destructive">{firstError}</p>}
            <div className="flex items-center justify-between gap-2">
                <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                        setRows((current) => [...current, { name: '', sets: '3', reps: '10', weight_kg: '' }])
                    }
                >
                    <Plus /> Add exercise
                </Button>
                <div className="flex gap-2">
                    <Button variant="ghost" size="sm" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button size="sm" onClick={save} disabled={saving}>
                        Save day
                    </Button>
                </div>
            </div>
        </div>
    );
}

function Fields({
    row,
    units,
    onChange,
    onRemove,
}: {
    row: Row;
    units: Units;
    onChange: (field: keyof Row, value: string) => void;
    onRemove?: () => void;
}) {
    return (
        <div className="flex flex-col gap-1.5 rounded-lg bg-muted/50 p-2">
            <div className="flex items-center gap-1.5">
                <Input
                    aria-label="Exercise"
                    placeholder="Exercise"
                    value={row.name}
                    onChange={(event) => onChange('name', event.target.value)}
                />
                <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label="Remove exercise"
                    onClick={onRemove}
                    disabled={!onRemove}
                >
                    <TrashBin />
                </Button>
            </div>
            <div className="grid grid-cols-3 gap-1.5">
                <NumberField label="Sets" value={row.sets} onChange={(value) => onChange('sets', value)} />
                <NumberField label="Reps" value={row.reps} onChange={(value) => onChange('reps', value)} />
                <NumberField
                    label={weightUnit(units)}
                    placeholder="BW"
                    decimal
                    value={row.weight_kg}
                    onChange={(value) => onChange('weight_kg', value)}
                />
            </div>
        </div>
    );
}

function NumberField({
    label,
    value,
    placeholder,
    decimal = false,
    onChange,
}: {
    label: string;
    value: string;
    placeholder?: string;
    decimal?: boolean;
    onChange: (value: string) => void;
}) {
    return (
        <label className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <span className="w-8 flex-none text-right">{label}</span>
            <Input
                inputMode={decimal ? 'decimal' : 'numeric'}
                placeholder={placeholder}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            />
        </label>
    );
}

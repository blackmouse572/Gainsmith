import { ArrowUturnCcwLeft, Check } from '@gravity-ui/icons';
import { Form, router } from '@inertiajs/react';
import { useState } from 'react';

import { type DailyTarget, targetMeta } from '@/components/context/types';
import { Button } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { Switch } from '@/components/ui/switch';
import { cn } from '@/lib/utils';

const keep = { preserveScroll: true, preserveState: true } as const;

/** Puts the Daily Target back as it was before its last change, the same Undo as on the Activity page. */
export function undoTargetChange(target: DailyTarget) {
    if (target.undo_activity_id === null) return;
    router.post(`/activity/${target.undo_activity_id}/undo`, {}, keep);
}

/**
 * Calories and protein side by side, saved together as a new Daily Target. Once the PT has set the numbers, an edit
 * stays the PT's; until then the Member can mark new numbers as their PT's. Used in Settings and on the Context page.
 */
export function DailyTargetEditor({
    target,
    onDone,
    className,
}: {
    target: DailyTarget;
    /** Shows Cancel, and closes the editor once saved. */
    onDone?: () => void;
    className?: string;
}) {
    const [fromPt, setFromPt] = useState(target.source === 'pt');
    const [calories, setCalories] = useState(String(target.calories));
    const [protein, setProtein] = useState(String(target.protein_g));
    const changed =
        calories !== String(target.calories) ||
        protein !== String(target.protein_g) ||
        fromPt !== (target.source === 'pt');

    return (
        <Form
            action="/daily-target"
            method="put"
            options={keep}
            onSuccess={onDone}
            className={cn('flex flex-col gap-4', className)}
        >
            {({ errors, processing }) => (
                <>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field
                            label="Calories"
                            name="calories"
                            unit="kcal"
                            inputMode="numeric"
                            value={calories}
                            onChange={(event) => setCalories(event.target.value.replace(/[^\d]/g, ''))}
                            hint={targetMeta(target)}
                            error={errors.calories}
                        />
                        <Field
                            label="Protein"
                            name="protein_g"
                            unit="g"
                            inputMode="numeric"
                            value={protein}
                            onChange={(event) => setProtein(event.target.value.replace(/[^\d]/g, ''))}
                            hint={proteinHint(Number(protein), target)}
                            error={errors.protein_g}
                        />
                    </div>

                    {target.source !== 'pt' && (
                        <label className="flex items-center justify-between gap-4 text-sm">
                            <span className="flex flex-col gap-0.5">
                                <span className="font-medium">These are my PT's numbers</span>
                                <span className="text-xs text-muted-foreground">
                                    The Weekly Review won't suggest changes to them.
                                </span>
                            </span>
                            <Switch checked={fromPt} onCheckedChange={setFromPt} />
                        </label>
                    )}
                    <input type="hidden" name="from_pt" value={fromPt ? 'true' : 'false'} />

                    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                        <p className="min-w-0 flex-1 basis-48 text-xs text-muted-foreground">
                            {target.source === 'pt'
                                ? "Your PT's numbers. Changes apply from today and stay your PT's."
                                : 'Changes apply from today. Earlier days keep the target they had.'}
                        </p>
                        <div className="ml-auto flex items-center gap-2">
                            {target.undo_activity_id !== null && !changed && (
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => undoTargetChange(target)}
                                >
                                    <ArrowUturnCcwLeft />
                                    Undo last change
                                </Button>
                            )}
                            {onDone && (
                                <Button type="button" variant="ghost" size="sm" onClick={onDone}>
                                    Cancel
                                </Button>
                            )}
                            <Button type="submit" size="sm" disabled={processing || !changed}>
                                <Check />
                                Save target
                            </Button>
                        </div>
                    </div>
                </>
            )}
        </Form>
    );
}

/** "About 1.9 g per kg of body weight", when the Context knows the Member's weight. */
function proteinHint(protein: number, target: DailyTarget) {
    if (!target.weight_kg || !Number.isFinite(protein) || protein <= 0) return targetMeta(target);
    const perKg = Math.round((protein / target.weight_kg) * 10) / 10;

    return `About ${perKg} g per kg of body weight`;
}

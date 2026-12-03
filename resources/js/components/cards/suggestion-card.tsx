import { ArrowUturnCcwLeft, Check } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { useState } from 'react';

import { CardShell } from '@/components/cards/card-shell';
import { FoodItemLine } from '@/components/cards/food-item-row';
import type { SuggestedFood, SuggestionCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';

const slots = { breakfast: 'Breakfast', lunch: 'Lunch', dinner: 'Dinner', snack: 'Snack' } as const;
const refresh = { preserveScroll: true, only: ['messages', 'today'] };

/** Suggestion Card: foods that close the Day's gap, why these, and one-tap Log it for each. */
export function SuggestionCard({ card, messageId }: { card: SuggestionCardData; messageId: number }) {
    return (
        <CardShell kicker={`${slots[card.slot]} ideas · ${card.time}`} accent>
            <h3 className="font-display text-lg leading-tight font-semibold tracking-tight text-balance">
                {card.title}
            </h3>
            {card.why && <p className="mb-1 text-xs text-muted-foreground">{card.why}</p>}
            <ul className="flex flex-col overflow-hidden rounded-[10px] border">
                {card.foods.map((food, index) => (
                    <li key={index} className="border-b bg-muted last:border-b-0">
                        <FoodItemLine item={food}>
                            <LogIt food={food} url={`/messages/${messageId}/suggested-meals`} index={index} />
                        </FoodItemLine>
                    </li>
                ))}
            </ul>
        </CardShell>
    );
}

function LogIt({ food, url, index }: { food: SuggestedFood; url: string; index: number }) {
    const [busy, setBusy] = useState(false);
    const track = { onStart: () => setBusy(true), onFinish: () => setBusy(false) };

    if (food.logged && food.activity_id) {
        const activityId = food.activity_id;
        return (
            <div className="flex shrink-0 items-center gap-1">
                <span className="inline-flex items-center gap-1 px-1 text-xs font-medium text-success">
                    <Check className="size-3.5" /> Logged
                </span>
                <Button
                    variant="ghost"
                    size="icon-sm"
                    className="size-7"
                    aria-label={`Undo ${food.name}`}
                    disabled={busy}
                    onClick={() => router.post(`/activity/${activityId}/undo`, undefined, { ...refresh, ...track })}
                >
                    <ArrowUturnCcwLeft className="size-3.5" />
                </Button>
            </div>
        );
    }

    return (
        <Button
            variant="outline"
            size="sm"
            className="h-7 shrink-0 bg-card px-2.5 text-xs"
            aria-label={`Log ${food.name}`}
            disabled={busy}
            onClick={() => router.post(url, { food: index }, { ...refresh, ...track })}
        >
            Log it
        </Button>
    );
}

import NumberFlow from '@number-flow/react';
import { useState } from 'react';

import { CardShell, EntryActions } from '@/components/cards/card-shell';
import { FoodItemRow } from '@/components/cards/food-item-row';
import { Badge } from '@/components/ui/badge';
import type { MealCardData } from '@/components/thread/types';
import { useArrival } from '@/hooks/use-arrival';

const slots = { breakfast: 'Breakfast', lunch: 'Lunch', dinner: 'Dinner', snack: 'Snack' } as const;

/**
 * Meal Card: the plate photo when there is one, the logged Meal's totals and its Food Items, each with Edit, and
 * Undo. A Meal with a best guess left in it is marked Low confidence, its totals approximate.
 */
export function MealCard({ card, fresh = false }: { card: MealCardData; fresh?: boolean }) {
    const [editing, setEditing] = useState<number | null>(null);
    const calories = useArrival(
        card.items.reduce((sum, item) => sum + item.calories, 0),
        fresh,
    );
    const protein = useArrival(Math.round(card.items.reduce((sum, item) => sum + item.protein_g, 0)), fresh);

    return (
        <CardShell
            kicker={`${slots[card.slot]} · ${card.time}`}
            dimmed={card.undone}
            badge={
                card.low_confidence &&
                !card.undone && (
                    <Badge tone="warning" appearance="tinted">
                        Low confidence
                    </Badge>
                )
            }
            footer={<EntryActions activityId={card.activity_id} at={card.at} undone={card.undone} />}
        >
            {card.photo_url && (
                <img
                    src={card.photo_url}
                    alt="Your plate"
                    className="-mx-2 -mt-2 mb-1.5 h-40 w-[calc(100%+1rem)] max-w-none rounded-[10px] object-cover"
                />
            )}
            <div className="mb-1 font-display text-xl font-semibold tracking-tight tabular-nums">
                {card.low_confidence && '~'}
                <NumberFlow value={calories} suffix=" kcal" /> · <NumberFlow value={protein} suffix=" g protein" />
            </div>
            <ul className="flex flex-col overflow-hidden rounded-[10px] border">
                {card.items.map((item) => (
                    <FoodItemRow
                        key={item.id}
                        item={item}
                        editable={!card.undone}
                        editing={editing === item.id}
                        onEdit={() => setEditing(item.id)}
                        onDone={() => setEditing(null)}
                    />
                ))}
            </ul>
        </CardShell>
    );
}

import { useState } from 'react';

import { WeeklyReviewCard } from '@/components/cards/weekly-review-card';
import type { WeeklyReviewCardData } from '@/components/thread/types';
import { Button } from '@/components/ui/button';
import { type Units, useUnits } from '@/lib/units';

import { signedKg } from './types';

const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', timeZone: 'UTC' });
const dayMonth = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
const date = (value: string) => new Date(`${value}T00:00:00Z`);

/** "23 – 29 Nov", or "30 Nov – 6 Dec" across a month. */
function range(review: WeeklyReviewCardData) {
    const start = date(review.starts_on);
    const end = date(review.ends_on);
    const first = start.getUTCMonth() === end.getUTCMonth() ? day.format(start) : dayMonth.format(start);

    return `${first} – ${dayMonth.format(end)}`;
}

function outcome(review: WeeklyReviewCardData) {
    const proposal = review.proposal;
    if (review.status === 'too_early') {
        return 'Too early to judge';
    }
    if (review.status === 'on_track') {
        return 'On Track, no change';
    }
    if (!proposal) {
        return 'Not on track, no change';
    }
    const to = proposal.to.toLocaleString('en');
    switch (review.state) {
        case 'applied':
            return `Target ${proposal.to > proposal.from ? 'raised' : 'lowered'} to ${to} kcal`;
        case 'pending':
            return `Proposed ${to} kcal`;
        case 'undone':
            return 'Target change undone';
        default:
            return 'Not on track, no change';
    }
}

function numbers(review: WeeklyReviewCardData, units: Units) {
    const parts = [];
    if (review.change_kg !== null) {
        parts.push(signedKg(review.change_kg, units));
    }
    if (review.logged_days > 0) {
        parts.push(`${review.calories.eaten.toLocaleString('en')} kcal a day`, `${review.protein.eaten} g protein`);
    }

    return parts.join(' · ') || 'No Weigh-ins or Meals logged';
}

/** Past Weekly Reviews on Progress, newest first. View opens the Card as it was posted. */
export function WeeklyReviews({ reviews }: { reviews: WeeklyReviewCardData[] }) {
    const units = useUnits();
    const [open, setOpen] = useState<number | null>(null);

    return (
        <section className="flex flex-col gap-2.5">
            <h2 className="text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                Past Weekly Reviews
            </h2>
            {reviews.length === 0 ? (
                <p className="rounded-2xl border bg-card px-4 py-3.5 text-sm text-muted-foreground">
                    Your first Weekly Review arrives on Sunday evening.
                </p>
            ) : (
                <div className="divide-y overflow-hidden rounded-2xl border bg-card">
                    {reviews.map((review) => (
                        <div key={review.weekly_review_id} className="flex flex-col gap-3 px-4 py-3">
                            <div className="flex items-center justify-between gap-3">
                                <div className="flex min-w-0 flex-col gap-0.5">
                                    <span className="text-sm font-medium">
                                        {range(review)} · {outcome(review)}
                                    </span>
                                    <span className="text-xs text-muted-foreground tabular-nums">
                                        {numbers(review, units)}
                                    </span>
                                </div>
                                <Button
                                    variant="outline"
                                    size="sm"
                                    aria-expanded={open === review.weekly_review_id}
                                    onClick={() =>
                                        setOpen(open === review.weekly_review_id ? null : review.weekly_review_id)
                                    }
                                >
                                    {open === review.weekly_review_id ? 'Hide' : 'View'}
                                </Button>
                            </div>
                            {open === review.weekly_review_id && <WeeklyReviewCard card={review} animated={false} />}
                        </div>
                    ))}
                </div>
            )}
        </section>
    );
}

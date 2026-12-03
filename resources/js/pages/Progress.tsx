import { Link } from '@inertiajs/react';

import { EmptyState } from '@/components/app/empty-state';
import { WeeklyReviews } from '@/components/progress/weekly-reviews';
import type { WeeklyReviewCardData } from '@/components/thread/types';
import { buttonVariants } from '@/components/ui/button';
import { AppLayout } from '@/layouts/app-layout';

export default function Progress({ weekly_reviews }: { weekly_reviews: WeeklyReviewCardData[] }) {
    return (
        <AppLayout
            title="Progress"
            actions={
                <Link href="/exercises" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                    Exercises
                </Link>
            }
        >
            {weekly_reviews.length === 0 ? (
                <EmptyState title="Your progress starts with one Weigh-in">
                    Log your weight in the Thread and your trend, eating against target and strength per Exercise will
                    build up here.
                </EmptyState>
            ) : (
                <div className="mx-auto w-full max-w-3xl px-4 py-6 lg:px-8">
                    <WeeklyReviews reviews={weekly_reviews} />
                </div>
            )}
        </AppLayout>
    );
}

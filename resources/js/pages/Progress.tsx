import { Link } from '@inertiajs/react';

import { EmptyState } from '@/components/app/empty-state';
import { buttonVariants } from '@/components/ui/button';
import { AppLayout } from '@/layouts/app-layout';

export default function Progress() {
    return (
        <AppLayout
            title="Progress"
            actions={
                <Link href="/exercises" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                    Exercises
                </Link>
            }
        >
            <EmptyState title="Your progress starts with one Weigh-in">
                Log your weight in the Thread and your trend, eating against target and strength per Exercise will build
                up here.
            </EmptyState>
        </AppLayout>
    );
}

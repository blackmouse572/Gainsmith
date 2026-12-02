import { EmptyState } from '@/components/app/empty-state';
import { AppLayout } from '@/layouts/app-layout';

export default function Onboarding() {
    return (
        <AppLayout title="Welcome to Gainsmith">
            <EmptyState title="Let's set your Daily Target">
                Next you'll share your body stats and goal, and connect your own AI key, so your coach can work out how
                much to eat to gain.
            </EmptyState>
        </AppLayout>
    );
}

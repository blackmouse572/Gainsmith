import { EmptyState } from '@/components/app/empty-state';
import { AppLayout } from '@/layouts/app-layout';

export default function Activity() {
    return (
        <AppLayout title="Activity">
            <EmptyState title="No changes yet">
                Every change the app makes, from a logged Meal to a new Memory, will be listed here with the message
                that caused it, and you can undo it.
            </EmptyState>
        </AppLayout>
    );
}

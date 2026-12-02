import { EmptyState } from '@/components/app/empty-state';
import { AppLayout } from '@/layouts/app-layout';

export default function Context() {
    return (
        <AppLayout title="Context">
            <EmptyState title="Nothing here yet">
                Everything your coach uses about you will gather here: your Daily Target, body stats, Memories, Training
                Plan and the photos you send.
            </EmptyState>
        </AppLayout>
    );
}

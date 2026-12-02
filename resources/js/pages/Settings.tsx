import { EmptyState } from '@/components/app/empty-state';
import { AppLayout } from '@/layouts/app-layout';

export default function Settings() {
    return (
        <AppLayout title="Settings">
            <EmptyState title="Settings">
                Your AI Connection, Daily Target, Check-ins and account will live here.
            </EmptyState>
        </AppLayout>
    );
}

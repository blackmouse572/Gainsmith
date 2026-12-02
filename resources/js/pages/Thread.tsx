import { Link } from '@inertiajs/react';

import { EmptyState } from '@/components/app/empty-state';
import { WorkPanel } from '@/components/app/work-panel';
import { AppLayout } from '@/layouts/app-layout';

const today = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'short' });

export default function Thread() {
    return (
        <AppLayout
            title="Thread"
            subtitle={today.format(new Date())}
            workPanel={
                <WorkPanel title="Context">
                    <p className="text-sm text-muted-foreground">
                        What your coach knows about you will show here: your Daily Target, body stats, Memories and
                        Training Plan.{' '}
                        <Link href="/context" className="text-foreground underline underline-offset-4">
                            Open Context
                        </Link>
                    </p>
                </WorkPanel>
            }
        >
            <div className="flex min-h-full items-center justify-center">
                <EmptyState title="What did you eat, lift or weigh?">
                    Tell me in your own words, in English or Vietnamese. I'll log it and keep you on pace for your Daily
                    Target.
                </EmptyState>
            </div>
        </AppLayout>
    );
}

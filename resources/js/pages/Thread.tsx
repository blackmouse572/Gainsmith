import { EmptyState } from '@/components/app/empty-state';
import { ContextPanel } from '@/components/context/context-panel';
import type { Context } from '@/components/context/types';
import { AppLayout } from '@/layouts/app-layout';

const today = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'short' });

export default function Thread({ context }: { context: Context }) {
    return (
        <AppLayout
            title="Thread"
            subtitle={today.format(new Date())}
            workPanel={{
                title: 'Context',
                content: <ContextPanel context={context} />,
            }}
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

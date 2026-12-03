import { Link } from '@inertiajs/react';
import { useState } from 'react';

import {
    BodyGrid,
    ContextSection,
    DailyTargetRows,
    NoMemories,
    TrainingPlanSection,
} from '@/components/context/context-sections';
import { type Editing, MemoryList } from '@/components/context/memory-list';
import type { Context } from '@/components/context/types';

const PANEL_MEMORIES = 3;

/** Context in the WorkPanel beside the Thread: the Daily Target, body, the latest Memories and the Training Plan. */
export function ContextPanel({ context }: { context: Context }) {
    const [editing, setEditing] = useState<Editing>(null);
    const seeAll = (
        <Link href="/context" className="font-medium underline underline-offset-2">
            See all
        </Link>
    );

    return (
        <div className="flex flex-col gap-5">
            {context.daily_target && (
                <ContextSection title="Daily Target">
                    <DailyTargetRows target={context.daily_target} />
                </ContextSection>
            )}
            {context.body && (
                <ContextSection title="Body">
                    <BodyGrid body={context.body} compact />
                </ContextSection>
            )}
            <ContextSection
                title="Memories"
                count={context.memories.length}
                action={context.memories.length > PANEL_MEMORIES && seeAll}
            >
                {context.memories.length > 0 ? (
                    <MemoryList
                        memories={context.memories}
                        limit={PANEL_MEMORIES}
                        editing={editing}
                        onEditingChange={setEditing}
                    />
                ) : (
                    <NoMemories />
                )}
            </ContextSection>
            <ContextSection title="Training Plan">
                <TrainingPlanSection plan={context.training_plan} />
            </ContextSection>
            <Link href="/context" className="self-center py-2 text-sm font-medium">
                Open Context as a page
            </Link>
        </div>
    );
}

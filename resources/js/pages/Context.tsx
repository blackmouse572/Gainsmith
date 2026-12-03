import { Plus } from '@gravity-ui/icons';
import { useState } from 'react';

import {
    BodyGrid,
    ContextSection,
    DailyTargetRows,
    NoMemories,
    PhotoGrid,
    TrainingPlanSection,
} from '@/components/context/context-sections';
import { DailyTargetEditor } from '@/components/context/daily-target-editor';
import { type Editing, MemoryList } from '@/components/context/memory-list';
import type { Context as ContextData } from '@/components/context/types';
import { Button } from '@/components/ui/button';
import { AppLayout } from '@/layouts/app-layout';

/** Everything the agent uses about the Member. Full page here; the Thread shows it in the WorkPanel on wide screens. */
export default function Context({ context }: { context: ContextData }) {
    const [editing, setEditing] = useState<Editing>(null);
    const [editingTarget, setEditingTarget] = useState(false);
    const hasMemories = context.memories.length > 0 || editing === 'new';

    return (
        <AppLayout title="Context" subtitle="Everything your coach works from">
            <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-4 py-6 lg:px-8 lg:py-8">
                <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
                    <div className="flex max-w-xl flex-col gap-1.5">
                        <h2 className="font-display text-2xl leading-tight font-bold tracking-tight lg:text-[28px]">
                            What Gainsmith knows about you
                        </h2>
                        <p className="text-sm text-muted-foreground">
                            The agent reads all of this before every reply. If something is wrong or out of date, fix it
                            here and it stops using the old version straight away.
                        </p>
                    </div>
                    <Button className="self-start sm:self-auto" onClick={() => setEditing('new')}>
                        <Plus />
                        Add memory
                    </Button>
                </header>

                <div className="grid items-start gap-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,24rem)]">
                    <div className="flex flex-col gap-8">
                        <ContextSection title="Memories" count={context.memories.length}>
                            {hasMemories ? (
                                <MemoryList
                                    memories={context.memories}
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
                    </div>

                    <div className="order-first flex flex-col gap-8 lg:order-none">
                        {context.daily_target && (
                            <ContextSection title="Daily Target">
                                {editingTarget ? (
                                    <DailyTargetEditor
                                        target={context.daily_target}
                                        onDone={() => setEditingTarget(false)}
                                        className="rounded-xl border bg-card p-3.5"
                                    />
                                ) : (
                                    <DailyTargetRows
                                        target={context.daily_target}
                                        onEdit={() => setEditingTarget(true)}
                                    />
                                )}
                            </ContextSection>
                        )}
                        {context.body && (
                            <ContextSection title="Body">
                                <BodyGrid body={context.body} />
                            </ContextSection>
                        )}
                        <ContextSection title="Photos you sent">
                            <PhotoGrid photos={context.photos} />
                        </ContextSection>
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}

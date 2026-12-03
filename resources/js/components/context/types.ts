import type { PlanOutline } from '@/components/plan/types';

export type MemorySource = 'onboarding' | 'thread' | 'context';

export interface Memory {
    id: number;
    text: string;
    source: MemorySource;
    created_at: string;
    updated_at: string;
}

/** The current Daily Target, from `ShownTarget`. */
export interface DailyTarget {
    calories: number;
    protein_g: number;
    source: 'calculated' | 'adjusted' | 'pt';
    created_at: string;
    from_weekly_review: boolean;
    /** The Activity item that made this the target, while Undo can take it back. */
    undo_activity_id: number | null;
    weight_kg: number | null;
}

export interface Body {
    weight_kg: number;
    weigh_ins_this_week: number;
    weighed_at: string;
    started_kg: number;
    started_at: string;
    height_cm: number;
    goal_weight_kg: number;
}

export interface Photo {
    url: string;
    caption: string;
    sent_at: string;
}

/** Everything the agent uses about the Member, from `context::Context`. */
export interface Context {
    memories: Memory[];
    daily_target: DailyTarget | null;
    body: Body | null;
    training_plan: PlanOutline | null;
    photos: Photo[];
}

export const MEMORY_MAX_LENGTH = 140;

const memorySources: Record<MemorySource, string> = {
    onboarding: 'From Onboarding',
    thread: 'Said in the Thread',
    context: 'Added in Context',
};

const targetSources: Record<DailyTarget['source'], string> = {
    calculated: 'Calculated in Onboarding',
    adjusted: 'Changed by you',
    pt: "Your PT's numbers",
};

export function memoryMeta(memory: Memory) {
    return `${memorySources[memory.source]} · ${shortDate(memory.created_at)}`;
}

export function targetMeta(target: DailyTarget) {
    const source = target.from_weekly_review ? 'Changed at the Weekly Review' : targetSources[target.source];

    return `${source} · ${shortDate(target.created_at)}`;
}

/** "today", or "3 Dec". */
export function shortDate(iso: string, now = new Date()) {
    const at = new Date(iso);
    if (at.toDateString() === now.toDateString()) return 'today';

    return at.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}

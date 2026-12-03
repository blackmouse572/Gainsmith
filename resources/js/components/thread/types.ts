import type { DayOutline } from '@/components/plan/types';

export type Intent =
    | 'weigh_in'
    | 'meal'
    | 'workout'
    | 'correction'
    | 'question'
    | 'small_talk'
    | 'training_plan'
    | 'planned_day';

export type WeighInCardData = {
    type: 'weigh_in';
    activity_id: number;
    weight_kg: number;
    weighed_at: string;
    time: string;
    day: string;
    average_7d: number;
    change_week: number | null;
    undone: boolean;
};

export type QuestionCardData = {
    type: 'question';
    question: string;
    hint: string;
    options: { label: string; intent: Intent }[];
    about_id: number;
};

export type PlanCardData = {
    type: 'plan';
    training_plan_id: number;
    name: string;
    replaces: string | null;
    days: DayOutline[];
    state: 'pending' | 'saved' | 'replaced' | 'cancelled';
};

export type PlannedDayCardData = {
    type: 'planned_day';
    day: string;
    plan_name: string;
    planned_day: DayOutline;
};

export type CardData = WeighInCardData | QuestionCardData | PlanCardData | PlannedDayCardData;

export type ThreadMessage = {
    id: number;
    author: 'member' | 'agent';
    text: string;
    status: 'pending' | 'done' | 'failed';
    reply_to_id: number | null;
    cards: CardData[];
    created_at: string;
};

export type ComposerInfo = {
    model: string | null;
    channel: string;
    time_zone: string;
};

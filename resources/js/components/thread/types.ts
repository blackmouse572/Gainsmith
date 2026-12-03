export type Intent = 'weigh_in' | 'meal' | 'workout' | 'correction' | 'question' | 'small_talk';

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

export type FixAiKeyCardData = {
    type: 'fix_ai_key';
    title: string;
    text: string;
    message_id: number;
    fixed: boolean;
};

export type CardData = WeighInCardData | QuestionCardData | FixAiKeyCardData;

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

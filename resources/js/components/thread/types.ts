export type Intent = 'weigh_in' | 'meal' | 'workout' | 'correction' | 'check_in' | 'question' | 'small_talk';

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

export type CheckInCardData = {
    type: 'check_in';
    check_in_id: number;
    kind: 'weigh_in' | 'evening' | 'reminder';
    kicker: string;
    superseded: boolean;
};

export type ConfirmCardData = {
    type: 'confirm';
    check_in_id: number;
    title: string;
    text: string;
    state: 'pending' | 'confirmed' | 'cancelled';
};

export type CardData = WeighInCardData | QuestionCardData | CheckInCardData | ConfirmCardData;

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

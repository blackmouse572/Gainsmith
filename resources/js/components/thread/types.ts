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

export type WorkoutSetData = { weight_kg: number | null; reps: number };

export type WorkoutCardData = {
    type: 'workout';
    activity_id: number;
    workout_id: number;
    time: string;
    day: string;
    exercises: { exercise_id: number; name: string; new: boolean; sets: WorkoutSetData[] }[];
    note: string | null;
    undone: boolean;
};

export type CardData = WeighInCardData | WorkoutCardData | QuestionCardData;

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

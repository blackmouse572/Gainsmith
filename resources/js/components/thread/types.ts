import type { DayOutline, ExerciseTarget } from '@/components/plan/types';

export type Intent =
    | 'weigh_in'
    | 'meal'
    | 'workout'
    | 'correction'
    | 'today'
    | 'question'
    | 'small_talk'
    | 'training_plan'
    | 'planned_day'
    | 'check_in'
    | 'suggestion';

export type WeighInCardData = {
    type: 'weigh_in';
    activity_id: number;
    weight_kg: number;
    weighed_at: string;
    time: string;
    day: string;
    average_7d: number;
    change_week: number | null;
    /** The local moment, "2026-12-04T07:30", where Change time starts. */
    at: string | null;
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

export type CheckInCardData = {
    type: 'check_in';
    check_in_id: number;
    kind: 'weigh_in' | 'lunch' | 'evening' | 'reminder' | 'pace';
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

export type WeeklyReviewCardData = {
    type: 'weekly_review';
    weekly_review_id: number;
    kicker: string;
    title: string;
    status: 'on_track' | 'off_track' | 'too_early';
    starts_on: string;
    ends_on: string;
    change_kg: number | null;
    logged_days: number;
    calories: Progress;
    protein: Progress;
    workouts: number;
    planned_workouts: number | null;
    proposal: { from: number; to: number } | null;
    state: 'pending' | 'applied' | 'kept' | 'undone' | 'outdated';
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

export type WorkoutSetData = { weight_kg: number | null; reps: number };

export type WorkoutCardData = {
    type: 'workout';
    activity_id: number;
    workout_id: number;
    time: string;
    day: string;
    exercises: { exercise_id: number; name: string; new: boolean; sets: WorkoutSetData[] }[];
    note: string | null;
    planned: { day_name: string; done: number; total: number; remaining: ExerciseTarget[] } | null;
    /** The local moment, "2026-12-04T07:30", where Change time starts. */
    at: string | null;
    undone: boolean;
};

export type RememberedCardData = {
    type: 'remembered';
    memory_id: number;
    text: string;
};

export type CardData =
    | WeighInCardData
    | WorkoutCardData
    | MealCardData
    | TodayCardData
    | QuestionCardData
    | RememberedCardData
    | PlanCardData
    | PlannedDayCardData
    | CheckInCardData
    | ConfirmCardData
    | FixAiKeyCardData
    | WeeklyReviewCardData
    | SuggestionCardData
    | FollowUpCardData;

export type FollowUpCardData = {
    type: 'follow_up';
    meal_id: number;
    question: string;
    options: string[];
    closed: boolean;
};

export type ThreadMessage = {
    id: number;
    author: 'member' | 'agent';
    text: string;
    photo_path: string | null;
    status: 'pending' | 'done' | 'failed' | 'stopped';
    reply_to_id: number | null;
    steers_id: number | null;
    reaction: string | null;
    cards: CardData[];
    /** The earlier moment the Member picked for what the message logs. */
    logged_at: string | null;
    created_at: string;
};

export type ComposerInfo = {
    model: string | null;
    channel: string;
    time_zone: string;
    /** The earliest local time an Entry may be logged for or moved to: "2026-11-05T04:00". */
    earliest: string;
    reactions: string[];
};

export type FoodItem = {
    id: number;
    name: string;
    amount: string;
    calories: number;
    protein_g: number;
    low_confidence: boolean;
};

export type MealCardData = {
    type: 'meal';
    activity_id: number;
    meal_id: number;
    slot: 'breakfast' | 'lunch' | 'dinner' | 'snack';
    time: string;
    items: FoodItem[];
    photo_url: string | null;
    low_confidence: boolean;
    /** The local moment, "2026-12-04T07:30", where Change time starts. */
    at: string | null;
    undone: boolean;
};

export type Progress = { eaten: number; target: number };

export type TodayCardData = {
    type: 'today';
    day: string;
    kcal: Progress | null;
    protein: Progress | null;
};

export type SuggestedFood = {
    name: string;
    amount: string;
    calories: number;
    protein_g: number;
    activity_id: number | null;
    logged: boolean;
};

export type SuggestionCardData = {
    type: 'suggestion';
    slot: MealCardData['slot'];
    time: string;
    title: string;
    why: string;
    foods: SuggestedFood[];
};

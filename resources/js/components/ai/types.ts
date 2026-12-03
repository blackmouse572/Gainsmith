export type Provider = 'open_router' | 'deep_seek';

export type CatalogueModel = {
    id: string;
    name: string;
    input_price: number | null;
    output_price: number | null;
    sees_photos: boolean;
    uses_tools: boolean;
    decides_only: boolean;
};

export type ConnectionSummary = {
    provider: Provider;
    key_last4: string;
    decision_model: string | null;
    main_model: string | null;
    checked_at: string | null;
    /** Set when a DeepSeek Member added an OpenRouter key so Jev makes the decisions. */
    jev_key_last4: string | null;
};

/** What the Connect your AI step and the AI providers page receive. Never the key itself. */
export type ConnectionPage = {
    connection: ConnectionSummary | null;
    models: CatalogueModel[];
    catalogue_error: string | null;
};

export type UsagePurpose = 'message' | 'meal_photo' | 'check_in';

/** This month's estimated spend on the Member's current provider, in US dollars. */
export type MonthOfUsage = {
    month: string;
    provider: Provider;
    cost: number;
    cost_per_day: number;
    tokens: number;
    tokens_per_day: number;
    lines: { purpose: UsagePurpose; count: number; cost: number }[];
    partly_priced: boolean;
};

export const providers: Record<
    Provider,
    { name: string; pitch: string; keysUrl: string; keysLabel: string; privacyUrl: string }
> = {
    open_router: {
        name: 'OpenRouter',
        pitch: 'One key, hundreds of models: Claude, GPT, Gemini, DeepSeek.',
        keysUrl: 'https://openrouter.ai/keys',
        keysLabel: 'openrouter.ai/keys',
        privacyUrl: 'https://openrouter.ai/privacy',
    },
    deep_seek: {
        name: 'DeepSeek',
        pitch: "Cheapest option. DeepSeek's own API with its own models.",
        keysUrl: 'https://platform.deepseek.com/api_keys',
        keysLabel: 'platform.deepseek.com/api_keys',
        privacyUrl: 'https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy.html',
    },
};

export function canBeMain(model: CatalogueModel) {
    return model.sees_photos && model.uses_tools && !model.decides_only;
}

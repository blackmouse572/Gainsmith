/** The agent's emoji on a Member message, beside its time: what the reply logged, at a glance. */
export function AgentReaction({ emoji }: { emoji: string }) {
    return (
        <span
            title="Gainsmith reacted"
            aria-label={`Gainsmith reacted ${emoji}`}
            className="inline-flex h-6 items-center rounded-full border bg-card px-1.5 text-sm motion-safe:animate-rise"
        >
            {emoji}
        </span>
    );
}

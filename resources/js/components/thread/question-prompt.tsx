import { CircleQuestion } from '@gravity-ui/icons';

import { Button } from '@/components/ui/button';
import type { QuestionCardData } from '@/components/thread/types';

/** The one-short-question fallback: up to four quick answers in one button group, or the Member just types. */
export function QuestionPrompt({
    card,
    answerable,
    onAnswer,
}: {
    card: QuestionCardData;
    answerable: boolean;
    onAnswer: (option: QuestionCardData['options'][number]) => void;
}) {
    return (
        <div className="flex max-w-[85%] flex-col gap-2.5 motion-safe:animate-rise">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <CircleQuestion className="size-3.5" />
                One question
            </span>
            <p className="text-base">{card.question}</p>
            <div className="flex w-fit" role="group" aria-label={card.question}>
                {card.options.map((option, index) => (
                    <Button
                        key={option.intent}
                        variant="outline"
                        size="sm"
                        disabled={!answerable}
                        onClick={() => onAnswer(option)}
                        className={
                            card.options.length === 1
                                ? undefined
                                : index === 0
                                  ? 'rounded-r-none'
                                  : index === card.options.length - 1
                                    ? '-ml-px rounded-l-none'
                                    : '-ml-px rounded-none'
                        }
                    >
                        {option.label}
                    </Button>
                ))}
            </div>
            <p className="text-xs text-muted-foreground">{card.hint}</p>
        </div>
    );
}

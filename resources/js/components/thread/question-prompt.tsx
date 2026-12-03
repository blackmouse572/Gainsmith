import { CircleQuestion } from '@gravity-ui/icons';

import { Button } from '@/components/ui/button';

/** The one-short-question prompt: up to four quick answers in one button group, or the Member just types. */
export function QuestionPrompt({
    question,
    hint,
    options,
    answerable,
    onAnswer,
}: {
    question: string;
    hint: string;
    options: string[];
    answerable: boolean;
    onAnswer: (index: number) => void;
}) {
    return (
        <div className="flex max-w-[85%] flex-col gap-2.5 motion-safe:animate-rise">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                <CircleQuestion className="size-3.5" />
                One question
            </span>
            <p className="text-base">{question}</p>
            {options.length > 0 && (
                <div className="flex w-fit flex-wrap" role="group" aria-label={question}>
                    {options.map((option, index) => (
                        <Button
                            key={option}
                            variant="outline"
                            size="sm"
                            disabled={!answerable}
                            onClick={() => onAnswer(index)}
                            className={
                                options.length === 1
                                    ? undefined
                                    : index === 0
                                      ? 'rounded-r-none'
                                      : index === options.length - 1
                                        ? '-ml-px rounded-l-none'
                                        : '-ml-px rounded-none'
                            }
                        >
                            {option}
                        </Button>
                    ))}
                </div>
            )}
            <p className="text-xs text-muted-foreground">{hint}</p>
        </div>
    );
}

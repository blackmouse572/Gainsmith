import type { ComponentProps, JSX } from 'react';
import Markdown, { type Components, type ExtraProps } from 'react-markdown';
import remarkGfm from 'remark-gfm';

import { cn } from '@/lib/utils';

/** A Markdown element drawn as `Tag` with the app's classes. The parsed node stays off the DOM. */
function styled<Tag extends keyof JSX.IntrinsicElements>(Tag: Tag, className: string) {
    return function Styled(props: ComponentProps<Tag> & ExtraProps) {
        const rest: Record<string, unknown> = { ...props };
        delete rest.node;
        const Element = Tag as unknown as (props: Record<string, unknown>) => JSX.Element;

        return <Element {...rest} className={cn(className, props.className as string | undefined)} />;
    };
}

/** How the coach's Markdown draws in the Thread: compact, on the app's own type scale and tokens. */
const components: Components = {
    p: styled('p', '[&:not(:first-child)]:mt-2.5'),
    h1: styled('h3', 'mt-4 mb-1.5 font-display text-lg font-semibold tracking-tight first:mt-0'),
    h2: styled('h3', 'mt-4 mb-1.5 font-display text-lg font-semibold tracking-tight first:mt-0'),
    h3: styled('h4', 'mt-3.5 mb-1 font-semibold first:mt-0'),
    h4: styled('h4', 'mt-3.5 mb-1 font-semibold first:mt-0'),
    ul: styled('ul', 'mt-2 flex list-disc flex-col gap-1 pl-5 marker:text-muted-foreground first:mt-0'),
    ol: styled('ol', 'mt-2 flex list-decimal flex-col gap-1 pl-5 marker:text-muted-foreground first:mt-0'),
    strong: styled('strong', 'font-semibold'),
    a: function Link(props) {
        return (
            <a
                href={props.href}
                target="_blank"
                rel="noopener noreferrer"
                className="font-medium text-foreground underline decoration-muted-foreground/50 underline-offset-2 hover:decoration-foreground"
            >
                {props.children}
            </a>
        );
    },
    blockquote: styled('blockquote', 'mt-2 border-l-2 pl-3 text-muted-foreground'),
    code: styled('code', 'rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]'),
    pre: styled('pre', 'mt-2 overflow-x-auto rounded-lg bg-muted p-3 text-sm'),
    hr: () => <hr className="my-3 border-border" />,
    table: function Table(props) {
        return (
            <div className="mt-2.5 overflow-x-auto rounded-[10px] border">
                <table className="w-full border-collapse text-sm tabular-nums">{props.children}</table>
            </div>
        );
    },
    th: styled('th', 'border-b bg-muted px-3 py-1.5 text-left font-medium'),
    td: styled('td', 'border-b px-3 py-1.5 [tr:last-child_&]:border-b-0'),
    img: () => null,
};

/** The coach's reply with its formatting: headings, lists, bold, links and tables. Raw HTML never renders. */
export function MarkdownText({ text, className }: { text: string; className?: string }) {
    return (
        <div className={cn('min-w-0 break-words', className)}>
            <Markdown remarkPlugins={[remarkGfm]} components={components}>
                {text}
            </Markdown>
        </div>
    );
}

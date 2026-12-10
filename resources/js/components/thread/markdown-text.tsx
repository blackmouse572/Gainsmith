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

type HastText = { type: 'text'; value: string; position?: { start: { offset?: number } } };
type HastElement = { type: 'element'; tagName: string; properties: Record<string, unknown>; children: HastNode[] };
type HastNode = HastText | HastElement | { type: string; children?: HastNode[] };

/** Code arrives whole. Whitespace between blocks and table rows is never wrapped, so tables keep valid children. */
const UNWRAPPED = new Set(['code', 'pre']);

/**
 * Wraps each word in its own span, and fades in those from `from` (an offset into the Markdown) on. React keys spans
 * by their place, so words already on screen stay put and only the words a reveal adds mount and play the fade.
 */
function fadeWords({ from }: { from: number }) {
    return (tree: HastNode) => wrapWords(tree, from);
}

function wrapWords(node: HastNode, from: number) {
    if (!('children' in node) || !node.children) return;
    node.children = node.children.flatMap((child): HastNode[] => {
        if (child.type === 'text' && 'value' in child && /\S/.test(child.value)) {
            const start = child.position?.start.offset ?? Infinity;
            let offset = start;

            return (child.value.match(/^\s*\S+\s*|\S+\s*/g) ?? []).map((word) => {
                const fades = offset + word.length > from;
                offset += word.length;

                return {
                    type: 'element',
                    tagName: 'span',
                    properties: fades ? { className: ['motion-safe:animate-word-in'] } : {},
                    children: [{ type: 'text', value: word }],
                };
            });
        }
        if (child.type === 'element' && 'tagName' in child && !UNWRAPPED.has(child.tagName)) wrapWords(child, from);

        return [child];
    });
}

/**
 * The coach's reply with its formatting: headings, lists, bold, links and tables. Raw HTML never renders. For a reply
 * still being revealed, `fadeFrom` fades in the words added past that offset.
 */
export function MarkdownText({ text, className, fadeFrom }: { text: string; className?: string; fadeFrom?: number }) {
    return (
        <div className={cn('min-w-0 break-words', className)}>
            <Markdown
                remarkPlugins={[remarkGfm]}
                rehypePlugins={fadeFrom === undefined ? [] : [[fadeWords, { from: fadeFrom }]]}
                components={components}
            >
                {text}
            </Markdown>
        </div>
    );
}

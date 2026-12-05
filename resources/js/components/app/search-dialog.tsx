import { Dialog } from '@base-ui/react/dialog';
import { ArrowRight, Comment, Magnifier, Person, WeightHanging } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import { type ComponentType, useEffect, useMemo, useState } from 'react';

import { destinations } from '@/components/app/nav';
import { Kbd } from '@/components/ui/kbd';
import { matchingSections } from '@/layouts/settings-layout';
import { cn } from '@/lib/utils';

type Hit = { id: number; text: string };
type Found = { exercises: Hit[]; memories: Hit[] };
type Result = {
    key: string;
    group: string;
    label: string;
    icon: ComponentType<{ className?: string }>;
    run: () => void;
};

/**
 * The sidebar's Search (⌘K): jump to a page or Settings section, find an Exercise or a Memory, or ask the coach
 * the words typed.
 */
export function SearchDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
    const [query, setQuery] = useState('');
    const [found, setFound] = useState<Found>({ exercises: [], memories: [] });
    const [active, setActive] = useState(0);
    const trimmed = query.trim();

    useEffect(() => {
        if (!open) setQuery('');
    }, [open]);

    useEffect(() => {
        if (!trimmed) {
            setFound({ exercises: [], memories: [] });
            return;
        }
        const controller = new AbortController();
        const timer = window.setTimeout(() => {
            fetch(`/search?q=${encodeURIComponent(trimmed)}`, {
                headers: { Accept: 'application/json' },
                signal: controller.signal,
            })
                .then((response) => (response.ok ? response.json() : { exercises: [], memories: [] }))
                .then(setFound)
                .catch(() => undefined);
        }, 150);

        return () => {
            window.clearTimeout(timer);
            controller.abort();
        };
    }, [trimmed]);

    const results = useMemo(() => {
        const go = (href: string) => () => {
            onOpenChange(false);
            router.visit(href);
        };
        const lower = trimmed.toLowerCase();
        const pages: Result[] = destinations
            .filter((destination) => destination.label.toLowerCase().includes(lower))
            .map((destination) => ({
                key: `page-${destination.key}`,
                group: 'Pages',
                label: destination.label,
                icon: destination.icon,
                run: go(destination.href),
            }));
        const settings: Result[] = trimmed
            ? matchingSections(trimmed).flatMap((section) =>
                  section.items.map((item) => ({
                      key: `settings-${item.href}`,
                      group: 'Settings',
                      label: item.title,
                      icon: item.icon,
                      run: go(item.href),
                  })),
              )
            : [];
        const exercises: Result[] = found.exercises.map((exercise) => ({
            key: `exercise-${exercise.id}`,
            group: 'Exercises',
            label: exercise.text,
            icon: WeightHanging,
            run: go('/exercises'),
        }));
        const memories: Result[] = found.memories.map((memory) => ({
            key: `memory-${memory.id}`,
            group: 'Memories',
            label: memory.text,
            icon: Person,
            run: go('/context'),
        }));
        const ask: Result[] = trimmed
            ? [
                  {
                      key: 'ask',
                      group: 'Coach',
                      label: `Ask the coach: “${trimmed}”`,
                      icon: Comment,
                      run: () => {
                          onOpenChange(false);
                          router.post('/thread/messages', { text: trimmed }, { onSuccess: () => router.visit('/') });
                      },
                  },
              ]
            : [];

        return [...pages, ...settings, ...exercises, ...memories, ...ask];
    }, [trimmed, found, onOpenChange]);

    useEffect(() => setActive(0), [results.length, trimmed]);

    const onKeyDown = (event: React.KeyboardEvent) => {
        if (event.key === 'ArrowDown') {
            event.preventDefault();
            setActive((index) => Math.min(index + 1, results.length - 1));
        } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            setActive((index) => Math.max(index - 1, 0));
        } else if (event.key === 'Enter') {
            event.preventDefault();
            results[active]?.run();
        }
    };

    return (
        <Dialog.Root open={open} onOpenChange={onOpenChange}>
            <Dialog.Portal>
                <Dialog.Backdrop className="fixed inset-0 z-50 bg-black/10 transition-opacity duration-150 supports-backdrop-filter:backdrop-blur-xs data-ending-style:opacity-0 data-starting-style:opacity-0" />
                <Dialog.Popup className="fixed top-[12vh] left-1/2 z-50 flex max-h-[70vh] w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 flex-col overflow-hidden rounded-2xl border bg-popover text-popover-foreground shadow-lg transition duration-150 data-ending-style:scale-95 data-ending-style:opacity-0 data-starting-style:scale-95 data-starting-style:opacity-0">
                    <Dialog.Title className="sr-only">Search</Dialog.Title>
                    <div className="flex items-center gap-2.5 border-b px-4">
                        <Magnifier className="size-4 shrink-0 text-muted-foreground" />
                        <input
                            autoFocus
                            value={query}
                            onChange={(event) => setQuery(event.target.value)}
                            onKeyDown={onKeyDown}
                            placeholder="Search pages, settings, Exercises, Memories…"
                            aria-label="Search"
                            role="combobox"
                            aria-expanded
                            aria-controls="search-results"
                            aria-activedescendant={results[active] ? `search-${results[active].key}` : undefined}
                            className="h-12 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
                        />
                        <Kbd>esc</Kbd>
                    </div>
                    <ul id="search-results" role="listbox" className="flex flex-col overflow-y-auto p-2">
                        {results.length === 0 && (
                            <li className="px-3 py-6 text-center text-sm text-muted-foreground">Nothing matches.</li>
                        )}
                        {results.map((result, index) => (
                            <li key={result.key} className="flex flex-col">
                                {result.group !== results[index - 1]?.group && (
                                    <span className="px-2.5 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
                                        {result.group}
                                    </span>
                                )}
                                <button
                                    id={`search-${result.key}`}
                                    type="button"
                                    role="option"
                                    aria-selected={index === active}
                                    onMouseMove={() => setActive(index)}
                                    onClick={result.run}
                                    className={cn(
                                        'flex h-9 items-center gap-2.5 rounded-lg px-2.5 text-left text-sm [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-muted-foreground',
                                        index === active && 'bg-accent',
                                    )}
                                >
                                    <result.icon />
                                    <span className="min-w-0 flex-1 truncate">{result.label}</span>
                                    {index === active && <ArrowRight />}
                                </button>
                            </li>
                        ))}
                    </ul>
                </Dialog.Popup>
            </Dialog.Portal>
        </Dialog.Root>
    );
}

/** ⌘K or Ctrl+K opens Search from anywhere in the app. */
export function useSearchShortcut(open: () => void) {
    useEffect(() => {
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key.toLowerCase() === 'k' && (event.metaKey || event.ctrlKey)) {
                event.preventDefault();
                open();
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [open]);
}

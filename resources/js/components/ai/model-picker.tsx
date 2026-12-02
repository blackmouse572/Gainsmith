import { useMemo, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { formatPrice } from '@/lib/format';

import { type CatalogueModel, canBeMain } from './types';

type Filter = 'all' | 'photos' | 'cheapest';

const PAGE = 5;

export function modelMeta(model: CatalogueModel) {
    const parts = [];
    if (model.input_price !== null && model.output_price !== null) {
        parts.push(`${formatPrice(model.input_price)} in`, `${formatPrice(model.output_price)} out`);
    }
    if (model.decides_only) parts.push('decisions only, no output cost');
    if (canBeMain(model)) parts.push('sees photos');

    return parts.join(' · ');
}

/** Doop "Model picker sheet": search the provider's live catalogue and pick one model. */
export function ModelPicker({
    title,
    models,
    selected,
    mainOnly,
    providerName,
    open,
    onOpenChange,
    onSelect,
}: {
    title: string;
    models: CatalogueModel[];
    selected: string | null;
    mainOnly: boolean;
    providerName: string;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onSelect: (id: string) => void;
}) {
    const [query, setQuery] = useState('');
    const [filter, setFilter] = useState<Filter>('all');
    const [shown, setShown] = useState(PAGE);

    // The main model must read photos and call tools, so the others aren't offered for it (ADR 0001).
    const eligible = useMemo(() => (mainOnly ? models.filter(canBeMain) : models), [models, mainOnly]);
    const matches = useMemo(() => {
        const words = query.toLowerCase().split(/\s+/).filter(Boolean);
        let list = eligible.filter((model) =>
            words.every((word) => `${model.name} ${model.id}`.toLowerCase().includes(word)),
        );
        if (filter === 'photos') list = list.filter(canBeMain);
        if (filter === 'cheapest') {
            list = [...list].sort(
                (a, b) => (a.input_price ?? Infinity) - (b.input_price ?? Infinity) || a.name.localeCompare(b.name),
            );
        }
        // Keep the current pick on top so it's always visible.
        return [...list.filter((model) => model.id === selected), ...list.filter((model) => model.id !== selected)];
    }, [eligible, query, filter, selected]);

    return (
        <Sheet open={open} onOpenChange={onOpenChange}>
            <SheetContent side="bottom" className="mx-auto max-h-[85dvh] max-w-xl rounded-t-2xl px-5 pt-5 pb-6">
                <SheetHeader className="p-0">
                    <SheetTitle className="font-display text-xl font-semibold">{title}</SheetTitle>
                    <SheetDescription className="sr-only">Pick a model from {providerName}.</SheetDescription>
                </SheetHeader>

                <label className="flex flex-col gap-1.5 text-sm font-medium">
                    Search {eligible.length} models
                    <Input
                        type="search"
                        value={query}
                        onChange={(event) => {
                            setQuery(event.target.value);
                            setShown(PAGE);
                        }}
                    />
                </label>

                <Tabs value={filter} onValueChange={(value) => setFilter(value as Filter)}>
                    <TabsList className="w-full">
                        <TabsTrigger value="all">All</TabsTrigger>
                        {!mainOnly && <TabsTrigger value="photos">Can see photos</TabsTrigger>}
                        <TabsTrigger value="cheapest">Cheapest</TabsTrigger>
                    </TabsList>
                </Tabs>

                <div className="-mx-1 flex min-h-0 flex-col overflow-y-auto px-1">
                    {matches.length === 0 ? (
                        <p className="py-6 text-center text-sm text-muted-foreground">No models match “{query}”.</p>
                    ) : (
                        <div className="flex flex-col overflow-hidden rounded-xl border bg-card">
                            {matches.slice(0, shown).map((model) => (
                                <div
                                    key={model.id}
                                    className="flex items-center justify-between gap-3 border-b px-3.5 py-3 last:border-b-0"
                                >
                                    <div className="flex min-w-0 flex-col gap-0.5">
                                        <span className="truncate text-sm font-medium">{model.name}</span>
                                        <span className="text-xs text-muted-foreground">
                                            {modelMeta(model) || model.id}
                                        </span>
                                    </div>
                                    {model.id === selected ? (
                                        <Badge appearance="soft" className="h-7 px-3">
                                            Selected
                                        </Badge>
                                    ) : (
                                        <Button variant="secondary" size="sm" onClick={() => onSelect(model.id)}>
                                            Select
                                        </Button>
                                    )}
                                </div>
                            ))}
                        </div>
                    )}
                    {matches.length > shown && (
                        <Button
                            variant="outline"
                            size="sm"
                            className="mx-auto mt-3"
                            onClick={() => setShown(shown + 20)}
                        >
                            Show {matches.length - shown} more models
                        </Button>
                    )}
                </div>

                <p className="text-xs text-muted-foreground">
                    Live list from {providerName}. Prices are in US dollars per 1M tokens, when {providerName} publishes
                    them.
                </p>
            </SheetContent>
        </Sheet>
    );
}

import { TrashBin } from '@gravity-ui/icons';
import { router } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { SettingsGroup, SettingsLayout } from '@/layouts/settings-layout';

type CheckInRow = {
    id: number;
    kind: 'weigh_in' | 'evening' | 'reminder' | 'pace' | 'weekly_review';
    title: string;
    description: string;
    time: string;
    enabled: boolean;
};

type Timing = { time_zone: string; quiet_from: string; quiet_until: string };

type Target = {
    calories: number;
    protein_g: number;
    source: 'calculated' | 'adjusted' | 'pt';
    suggests_targets: boolean;
};

const sources = { calculated: 'Calculated from your body stats', adjusted: 'Adjusted by you', pt: 'Set by your PT' };

const halfHours = Array.from({ length: 48 }, (_, index) => {
    const hours = String(Math.floor(index / 2)).padStart(2, '0');
    return `${hours}:${index % 2 ? '30' : '00'}`;
});

/** Every half hour, plus `current` when it falls between them, such as a 09:15 reminder. */
function timesWith(current: string) {
    return halfHours.includes(current) ? halfHours : [...halfHours, current].sort();
}

const save = { preserveScroll: true, preserveState: true } as const;

export default function Targets({
    check_ins,
    timing,
    target,
}: {
    check_ins: CheckInRow[];
    timing: Timing;
    target: Target | null;
}) {
    const change = (row: CheckInRow, next: Partial<Pick<CheckInRow, 'enabled' | 'time'>>) => {
        const { enabled, time } = { ...row, ...next };
        router.put(`/check-ins/${row.id}`, { enabled, time }, save);
    };
    const quietHours = (next: Partial<Pick<Timing, 'quiet_from' | 'quiet_until'>>) =>
        router.put('/settings/quiet-hours', { ...timing, ...next }, save);

    return (
        <SettingsLayout
            title="Targets and check-ins"
            description="The numbers the coach holds you to, and when it reaches out first."
        >
            {target && (
                <SettingsGroup
                    title="Daily Target"
                    description="What Today, Progress and every Suggestion Card measure against."
                >
                    <Rows>
                        <Row title="Current target" description={sources[target.source]}>
                            <span className="text-sm tabular-nums">
                                {target.calories.toLocaleString('en')} kcal · {target.protein_g} g protein
                            </span>
                        </Row>
                        <Row
                            title="Suggest a new target each Sunday"
                            description="The Weekly Review proposes one. You always choose whether to apply it."
                        >
                            <Switch
                                checked={target.suggests_targets}
                                onCheckedChange={(enabled) =>
                                    router.put('/settings/target-suggestions', { enabled }, save)
                                }
                                aria-label="Suggest a new target each Sunday"
                            />
                        </Row>
                    </Rows>
                </SettingsGroup>
            )}

            <SettingsGroup title="Check-ins" description="Messages the coach starts on its own, at times you set.">
                <Rows>
                    {check_ins.map((row) => (
                        <Row key={row.id} title={row.title} description={row.description}>
                            {row.kind === 'reminder' && (
                                <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    aria-label={`Remove ${row.title}`}
                                    onClick={() => router.delete(`/check-ins/${row.id}`, save)}
                                >
                                    <TrashBin />
                                </Button>
                            )}
                            <Switch
                                checked={row.enabled}
                                onCheckedChange={(enabled) => change(row, { enabled })}
                                aria-label={row.title}
                            />
                            <NativeSelect
                                className="w-28"
                                value={row.time}
                                onChange={(event) => change(row, { time: event.target.value })}
                                aria-label={`${row.title} time`}
                            >
                                {timesWith(row.time).map((time) => (
                                    <NativeSelectOption key={time} value={time}>
                                        {row.kind === 'weekly_review' ? `Sun ${time}` : time}
                                    </NativeSelectOption>
                                ))}
                            </NativeSelect>
                        </Row>
                    ))}
                </Rows>
                <p className="text-xs text-muted-foreground">
                    Ask the coach in the Thread for your own, like “remind me to take creatine at 21:00 every day”.
                </p>
            </SettingsGroup>

            <SettingsGroup title="Timing" description="Check-ins follow these, wherever you are.">
                <Rows>
                    <Row title="Time zone" description="Check-in times are in this zone">
                        <span className="text-sm">{timing.time_zone.replaceAll('_', ' ')}</span>
                    </Row>
                    <Row
                        title="Quiet hours"
                        description="No Check-ins in this window; they wait until it ends. At most 3 a day."
                    >
                        <NativeSelect
                            className="w-24"
                            value={timing.quiet_from}
                            onChange={(event) => quietHours({ quiet_from: event.target.value })}
                            aria-label="Quiet hours start"
                        >
                            {timesWith(timing.quiet_from).map((time) => (
                                <NativeSelectOption key={time} value={time}>
                                    {time}
                                </NativeSelectOption>
                            ))}
                        </NativeSelect>
                        <span className="text-sm text-muted-foreground">–</span>
                        <NativeSelect
                            className="w-24"
                            value={timing.quiet_until}
                            onChange={(event) => quietHours({ quiet_until: event.target.value })}
                            aria-label="Quiet hours end"
                        >
                            {timesWith(timing.quiet_until).map((time) => (
                                <NativeSelectOption key={time} value={time}>
                                    {time}
                                </NativeSelectOption>
                            ))}
                        </NativeSelect>
                    </Row>
                </Rows>
            </SettingsGroup>
        </SettingsLayout>
    );
}

function Rows({ children }: { children: ReactNode }) {
    return <div className="divide-y overflow-hidden rounded-2xl border bg-card">{children}</div>;
}

/** A SettingsRow: what it is on the left, its controls on the right. */
function Row({ title, description, children }: { title: string; description: string; children: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-4 py-3.5">
            <div className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5">
                <span className="text-sm font-medium">{title}</span>
                <span className="text-xs text-muted-foreground">{description}</span>
            </div>
            <div className="flex items-center gap-3">{children}</div>
        </div>
    );
}

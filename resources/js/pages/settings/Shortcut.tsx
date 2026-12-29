import { router } from '@inertiajs/react';
import { Check, Copy } from '@gravity-ui/icons';
import { type ReactNode, useState } from 'react';

import { Button } from '@/components/ui/button';
import { SettingsGroup, SettingsLayout, SettingsRow, SettingsRows } from '@/layouts/settings-layout';

type ShortcutKey = { key_last4: string; last_used_at: string | null };

const keep = { preserveScroll: true } as const;

export default function Shortcut({ key_info, new_key }: { key_info: ShortcutKey | null; new_key: string | null }) {
    const [confirming, setConfirming] = useState(false);
    const link = `${typeof window === 'undefined' ? '' : window.location.origin}/api/thread/messages`;
    const makeKey = () => router.post('/settings/shortcut', {}, { ...keep, onSuccess: () => setConfirming(false) });

    return (
        <SettingsLayout
            title="iPhone Shortcut"
            description="Say what you ate, lifted or weighed, or snap your plate, and it lands in your Thread without opening Gainsmith."
        >
            <SettingsGroup
                title="Your key"
                description="Lets the Shortcut message your coach as you, so keep it private. Turn it off here any time."
            >
                <SettingsRows>
                    {new_key ? (
                        <CopyRow
                            title="Authorization"
                            value={`Bearer ${new_key}`}
                            note="Copy it now. It won't be shown again."
                        />
                    ) : key_info ? (
                        <SettingsRow
                            title={`Key ending in ${key_info.key_last4}`}
                            description={
                                key_info.last_used_at
                                    ? `Last used ${new Date(key_info.last_used_at).toLocaleString()}`
                                    : 'Not used yet'
                            }
                        >
                            {confirming ? (
                                <>
                                    <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                                        Keep
                                    </Button>
                                    <Button size="sm" onClick={makeKey}>
                                        Replace key
                                    </Button>
                                </>
                            ) : (
                                <>
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        onClick={() => router.delete('/settings/shortcut', keep)}
                                    >
                                        Turn off
                                    </Button>
                                    <Button variant="secondary" size="sm" onClick={() => setConfirming(true)}>
                                        New key
                                    </Button>
                                </>
                            )}
                        </SettingsRow>
                    ) : (
                        <SettingsRow title="No key yet" description="Make one to start">
                            <Button size="sm" onClick={makeKey}>
                                Make a key
                            </Button>
                        </SettingsRow>
                    )}
                    <CopyRow title="URL" value={link} />
                </SettingsRows>
                {confirming && (
                    <p className="text-xs text-muted-foreground">
                        Your current Shortcut stops working until you paste the new key into it.
                    </p>
                )}
            </SettingsGroup>

            <SettingsGroup title="Build the Shortcut" description="About two minutes, once, on your iPhone.">
                <ol className="flex flex-col divide-y overflow-hidden rounded-2xl border bg-card">
                    <Step number={1} title="Start a new Shortcut">
                        Open the Shortcuts app, tap <b>+</b> and name it <b>Log to Gainsmith</b>.
                    </Step>
                    <Step number={2} title="Add “Dictate Text”">
                        Pick the language you speak. To type instead, add <b>Ask for Input</b>.
                    </Step>
                    <Step number={3} title="Add “Get Contents of URL”">
                        Paste the URL from above, then open the action's options and set:
                        <ul className="mt-2 flex list-disc flex-col gap-1 pl-4">
                            <li>
                                Method: <b>POST</b>
                            </li>
                            <li>
                                Headers: add <b>Authorization</b> and paste your key as its value
                            </li>
                            <li>
                                Request Body: <b>JSON</b>, with a Text field called <b>text</b> set to{' '}
                                <b>Dictated Text</b>
                            </li>
                        </ul>
                    </Step>
                    <Step number={4} title="Add “Show Notification”">
                        Set its text to <b>Contents of URL</b>, so you see what was logged.
                    </Step>
                    <Step number={5} title="Run it once">
                        Allow it to connect to Gainsmith. From then on say “Hey Siri, Log to Gainsmith”, or put it on
                        the Action button, Back Tap or your Home Screen.
                    </Step>
                </ol>
            </SettingsGroup>

            <SettingsGroup
                title="Add a photo Shortcut"
                description="Optional. A second Shortcut for meals you'd rather show than describe."
            >
                <ol className="flex flex-col divide-y overflow-hidden rounded-2xl border bg-card">
                    <Step number={1} title="Duplicate the first one">
                        Touch and hold <b>Log to Gainsmith</b>, tap <b>Duplicate</b>, and rename the copy{' '}
                        <b>Photo to Gainsmith</b>.
                    </Step>
                    <Step number={2} title="Swap “Dictate Text” for “Take Photo”">
                        To pick one you already took, add <b>Select Photos</b> instead.
                    </Step>
                    <Step number={3} title="Add “Resize Image”, then “Convert Image”">
                        Put both before Get Contents of URL. Resize to a width of <b>1568</b> with automatic height, and
                        convert to <b>JPEG</b>.
                    </Step>
                    <Step number={4} title="Send the photo">
                        In Get Contents of URL, change Request Body to <b>Form</b>. Add a File field called <b>photo</b>{' '}
                        set to <b>Converted Image</b>. For a caption, also add a Text field called <b>text</b>.
                    </Step>
                </ol>
            </SettingsGroup>
        </SettingsLayout>
    );
}

function Step({ number, title, children }: { number: number; title: string; children: ReactNode }) {
    return (
        <li className="flex gap-3 px-4 py-3.5">
            <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-semibold tabular-nums">
                {number}
            </span>
            <div className="flex min-w-0 flex-col gap-0.5">
                <span className="text-sm font-medium">{title}</span>
                <div className="text-sm text-muted-foreground [&_b]:font-medium [&_b]:text-foreground">{children}</div>
            </div>
        </li>
    );
}

function CopyRow({ title, value, note }: { title: string; value: string; note?: string }) {
    const [copied, setCopied] = useState(false);
    const copy = async () => {
        await navigator.clipboard.writeText(value);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <div className="flex items-center justify-between gap-4 px-4 py-3.5">
            <div className="flex min-w-0 flex-col gap-0.5">
                <span className="text-sm font-medium">{title}</span>
                <code className="font-mono text-xs break-all text-muted-foreground select-all">{value}</code>
                {note && <span className="text-xs text-muted-foreground">{note}</span>}
            </div>
            <Button variant="secondary" size="sm" className="shrink-0" onClick={copy}>
                {copied ? <Check /> : <Copy />} {copied ? 'Copied' : 'Copy'}
            </Button>
        </div>
    );
}

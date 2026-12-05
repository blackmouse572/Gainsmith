import { LayoutSideContentRight } from '@gravity-ui/icons';
import { type ReactNode, useEffect, useState } from 'react';

import { AppSidebar } from '@/components/app/app-sidebar';
import { WorkPanel } from '@/components/app/work-panel';
import { Button } from '@/components/ui/button';
import { SidebarInset, SidebarProvider, SidebarTrigger } from '@/components/ui/sidebar';
import { applyAppearance, useAppearance } from '@/lib/appearance';
import { cn } from '@/lib/utils';

interface Props {
    title: string;
    subtitle?: string;
    actions?: ReactNode;
    workPanel?: { title: string; content: ReactNode };
    children: ReactNode;
}

/**
 * The inset app shell (ADR 0003): the sidebar on the muted page, the main panel, and an optional
 * WorkPanel beside it on wide screens. Below lg the sidebar slides out as a Sheet; there is no bottom nav.
 */
export function AppLayout({ title, subtitle, actions, workPanel, children }: Props) {
    const [panelOpen, setPanelOpen] = useRemembered('gainsmith.work-panel');
    const appearance = useAppearance();
    useEffect(() => applyAppearance(appearance), [appearance]);

    return (
        <SidebarProvider defaultOpen={sidebarWasOpen()} className="h-svh min-h-0 overflow-hidden">
            <AppSidebar />
            <SidebarInset className="min-w-0 flex-row gap-2 bg-transparent lg:m-2 lg:ml-0 lg:shadow-none lg:peer-data-[state=collapsed]:ml-0">
                <div className="flex min-w-0 flex-1 flex-col bg-card lg:rounded-xl lg:border dark:bg-[color-mix(in_srgb,var(--color-card)_70%,var(--color-background))]">
                    <header className="flex h-14 shrink-0 items-center gap-3 border-b px-3 lg:h-12 lg:px-4">
                        <SidebarTrigger className="lg:hidden" aria-label="Open menu" />
                        <h1 className="text-sm font-semibold">{title}</h1>
                        {subtitle && <span className="text-xs text-muted-foreground">{subtitle}</span>}
                        <div className="ml-auto flex items-center gap-2">
                            {actions}
                            {workPanel && !panelOpen && (
                                <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    className="hidden xl:inline-flex"
                                    aria-label={`Open ${workPanel.title}`}
                                    aria-expanded={false}
                                    onClick={() => setPanelOpen(true)}
                                >
                                    <LayoutSideContentRight />
                                </Button>
                            )}
                        </div>
                    </header>
                    <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
                </div>

                {workPanel && (
                    <div
                        inert={!panelOpen}
                        className={cn(
                            'hidden overflow-hidden transition-[width,opacity,margin] duration-300 ease-out xl:flex',
                            panelOpen ? 'w-[380px] opacity-100' : '-ml-2 w-0 opacity-0',
                        )}
                    >
                        <WorkPanel title={workPanel.title} onClose={() => setPanelOpen(false)}>
                            {workPanel.content}
                        </WorkPanel>
                    </div>
                )}
            </SidebarInset>
        </SidebarProvider>
    );
}

/** shadcn's Sidebar stores its state in the sidebar_state cookie. */
function sidebarWasOpen() {
    return typeof document === 'undefined' || !document.cookie.includes('sidebar_state=false');
}

/** An open/closed state remembered per browser, open by default. */
function useRemembered(key: string) {
    const [open, setOpen] = useState(true);

    useEffect(() => {
        try {
            setOpen(localStorage.getItem(key) !== 'closed');
        } catch {
            // Storage can be unavailable (private mode); the panel then just starts open...
        }
    }, [key]);

    const update = (next: boolean) => {
        setOpen(next);
        try {
            localStorage.setItem(key, next ? 'open' : 'closed');
        } catch {
            // See above...
        }
    };

    return [open, update] as const;
}

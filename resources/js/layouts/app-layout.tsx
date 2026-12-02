import { Bars } from '@gravity-ui/icons';
import { type ReactNode, useState } from 'react';

import { AppSidebar } from '@/components/app/app-sidebar';
import { Button } from '@/components/ui/button';
import { Sheet, SheetContent, SheetTitle } from '@/components/ui/sheet';

interface Props {
    title: string;
    subtitle?: string;
    actions?: ReactNode;
    workPanel?: ReactNode;
    children: ReactNode;
}

/**
 * The inset app shell (ADR 0003): sidebar on the muted page, the main panel, and an optional
 * WorkPanel beside it on wide screens. Below lg the sidebar slides out as a Sheet; there is no bottom nav.
 */
export function AppLayout({ title, subtitle, actions, workPanel, children }: Props) {
    const [menuOpen, setMenuOpen] = useState(false);

    return (
        <>
            <div className="flex h-dvh gap-2 bg-background p-0 lg:p-2 lg:pl-0">
                <div className="hidden lg:block">
                    <AppSidebar />
                </div>

                <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
                    <SheetContent side="left" className="lg:hidden">
                        <SheetTitle className="sr-only">Menu</SheetTitle>
                        <AppSidebar
                            className="w-full px-3 pt-[max(12px,env(safe-area-inset-top))]"
                            onNavigate={() => setMenuOpen(false)}
                            onCollapse={() => setMenuOpen(false)}
                        />
                    </SheetContent>
                </Sheet>

                <main className="flex min-w-0 flex-1 flex-col bg-card lg:rounded-xl lg:border dark:bg-[color-mix(in_srgb,var(--color-card)_70%,var(--color-background))]">
                    <header className="flex h-14 shrink-0 items-center gap-3 border-b px-3 lg:h-12 lg:px-4">
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            className="lg:hidden"
                            aria-label="Open menu"
                            onClick={() => setMenuOpen(true)}
                        >
                            <Bars />
                        </Button>
                        <h1 className="text-sm font-semibold">{title}</h1>
                        {subtitle && <span className="text-xs text-muted-foreground">{subtitle}</span>}
                        <div className="ml-auto flex items-center gap-2">{actions}</div>
                    </header>
                    <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
                </main>

                {workPanel && <div className="hidden xl:flex">{workPanel}</div>}
            </div>
        </>
    );
}

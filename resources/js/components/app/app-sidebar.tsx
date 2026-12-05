import { ArrowRightFromSquare, Magnifier, Plus } from '@gravity-ui/icons';
import { Link, usePage } from '@inertiajs/react';
import { useCallback, useState } from 'react';

import { BrandMark } from '@/components/app/brand-mark';
import { SearchDialog, useSearchShortcut } from '@/components/app/search-dialog';
import { destinations, isActive } from '@/components/app/nav';
import { Kbd } from '@/components/ui/kbd';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarGroupContent,
    SidebarGroupLabel,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarRail,
    SidebarTrigger,
    useSidebar,
} from '@/components/ui/sidebar';
import { cn } from '@/lib/utils';

export interface TodaySummary {
    kcal: { eaten: number; target: number };
    protein: { eaten: number; target: number };
}

/**
 * Left sidebar of the app shell, built on shadcn's Sidebar (Base UI) following ReUI's
 * icon-rail pattern (c-sidebar-2): it collapses to icons with tooltips and becomes a Sheet on narrow screens.
 */
export function AppSidebar() {
    const { url, props } = usePage<{ member?: Member | null; today?: TodaySummary | null }>();
    const today = props.today;
    const { isMobile, setOpenMobile } = useSidebar();
    const closeOnMobile = () => isMobile && setOpenMobile(false);
    const [searching, setSearching] = useState(false);
    const openSearch = useCallback(() => {
        if (isMobile) setOpenMobile(false);
        setSearching(true);
    }, [isMobile, setOpenMobile]);
    useSearchShortcut(openSearch);

    return (
        <>
            <SearchDialog open={searching} onOpenChange={setSearching} />
            <Sidebar variant="inset" collapsible="icon">
                <SidebarHeader>
                    <div className="flex items-center gap-2.5 px-1 pt-1 group-data-[collapsible=icon]:flex-col group-data-[collapsible=icon]:px-0">
                        <BrandMark className="size-7 group-data-[collapsible=icon]:size-6" />
                        <span className="flex-1 truncate font-display text-base font-semibold tracking-tight group-data-[collapsible=icon]:hidden">
                            Gainsmith
                        </span>
                        <SidebarTrigger className="text-muted-foreground" />
                    </div>

                    <SidebarMenu className="mt-2 gap-1">
                        <SidebarMenuItem>
                            <SidebarMenuButton
                                variant="outline"
                                onClick={openSearch}
                                tooltip="Search"
                                className="h-[34px] bg-card text-muted-foreground"
                            >
                                <Magnifier />
                                <span className="flex-1">Search</span>
                                <Kbd className="group-data-[collapsible=icon]:hidden">⌘K</Kbd>
                            </SidebarMenuButton>
                        </SidebarMenuItem>
                        <SidebarMenuItem>
                            <SidebarMenuButton
                                tooltip="Log something"
                                className="h-[34px] font-medium"
                                render={<Link href="/" onClick={closeOnMobile} />}
                            >
                                <Plus className="text-plate" />
                                <span>Log something</span>
                            </SidebarMenuButton>
                        </SidebarMenuItem>
                    </SidebarMenu>
                </SidebarHeader>

                <SidebarContent>
                    <SidebarGroup>
                        <SidebarGroupContent>
                            <SidebarMenu className="gap-0.5">
                                {destinations.map((destination) => {
                                    const active = isActive(destination, url);
                                    const Icon = active ? destination.activeIcon : destination.icon;

                                    return (
                                        <SidebarMenuItem key={destination.key}>
                                            <SidebarMenuButton
                                                isActive={active}
                                                tooltip={destination.label}
                                                aria-current={active ? 'page' : undefined}
                                                className="h-[34px] font-medium text-muted-foreground hover:text-foreground data-active:text-foreground data-active:shadow-[0_0_0_1px_var(--color-border),0_1px_2px_rgb(0_0_0/0.05)]"
                                                render={<Link href={destination.href} onClick={closeOnMobile} />}
                                            >
                                                <Icon />
                                                <span>{destination.label}</span>
                                            </SidebarMenuButton>
                                        </SidebarMenuItem>
                                    );
                                })}
                            </SidebarMenu>
                        </SidebarGroupContent>
                    </SidebarGroup>

                    <SidebarGroup className="group-data-[collapsible=icon]:hidden">
                        <SidebarGroupLabel className="text-[11px] font-semibold tracking-wide uppercase">
                            Today
                        </SidebarGroupLabel>
                        <SidebarGroupContent>
                            <TodayBars today={today} />
                        </SidebarGroupContent>
                    </SidebarGroup>
                </SidebarContent>

                {props.member && (
                    <SidebarFooter>
                        <MemberMenu member={props.member} />
                    </SidebarFooter>
                )}
                <SidebarRail />
            </Sidebar>
        </>
    );
}

interface Member {
    name: string;
    email: string;
}

function MemberMenu({ member }: { member: Member }) {
    return (
        <SidebarMenu>
            <SidebarMenuItem className="flex items-center gap-2.5 px-1 group-data-[collapsible=icon]:flex-col group-data-[collapsible=icon]:px-0">
                <span
                    aria-hidden
                    className="flex size-8 shrink-0 items-center justify-center rounded-full border bg-card font-display text-sm font-semibold"
                >
                    {member.name.trim().charAt(0).toUpperCase()}
                </span>
                <span className="flex min-w-0 flex-1 flex-col group-data-[collapsible=icon]:hidden">
                    <span className="truncate text-sm font-medium">{member.name}</span>
                    <span className="truncate text-xs text-muted-foreground">{member.email}</span>
                </span>
                <SidebarMenuButton
                    tooltip="Log out"
                    aria-label="Log out"
                    className="size-8 justify-center p-0 text-muted-foreground hover:text-foreground"
                    render={<Link href="/logout" method="post" as="button" />}
                >
                    <ArrowRightFromSquare />
                </SidebarMenuButton>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}

function TodayBars({ today }: { today?: TodaySummary | null }) {
    return (
        <div className="mx-1 flex flex-col gap-1.5 rounded-[12px] border bg-card p-3">
            <Bar label="Calories" unit="" value={today?.kcal} tone="bg-plate" />
            <Bar label="Protein" unit=" g" value={today?.protein} tone="bg-foreground" />
        </div>
    );
}

function Bar({
    label,
    unit,
    value,
    tone,
}: {
    label: string;
    unit: string;
    value?: { eaten: number; target: number };
    tone: string;
}) {
    const fill = value && value.target > 0 ? Math.min(100, Math.round((value.eaten / value.target) * 10) * 10) : 0;

    return (
        <>
            <div className="flex justify-between text-xs text-muted-foreground">
                <span>{label}</span>
                <b className="font-medium text-foreground tabular-nums">
                    {value ? `${value.eaten.toLocaleString('en')} / ${value.target.toLocaleString('en')}${unit}` : '—'}
                </b>
            </div>
            <div
                role="progressbar"
                aria-label={label}
                aria-valuenow={fill}
                aria-valuemin={0}
                aria-valuemax={100}
                className="mb-1 h-[5px] overflow-hidden rounded-full bg-muted"
            >
                <i className={cn('block h-full rounded-full transition-[width]', tone)} style={{ width: `${fill}%` }} />
            </div>
        </>
    );
}

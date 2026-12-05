import {
    ChartLine,
    ClockArrowRotateLeft,
    ClockFill,
    Comment,
    CommentFill,
    Gear,
    ListUl,
    Person,
    PersonFill,
} from '@gravity-ui/icons';
import type { ComponentType, SVGProps } from 'react';

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

export interface Destination {
    key: 'thread' | 'progress' | 'exercises' | 'context' | 'activity' | 'settings';
    label: string;
    href: string;
    icon: Icon;
    activeIcon: Icon;
}

export const destinations: Destination[] = [
    { key: 'thread', label: 'Thread', href: '/', icon: Comment, activeIcon: CommentFill },
    { key: 'progress', label: 'Progress', href: '/progress', icon: ChartLine, activeIcon: ChartLine },
    { key: 'exercises', label: 'Exercises', href: '/exercises', icon: ListUl, activeIcon: ListUl },
    { key: 'context', label: 'Context', href: '/context', icon: Person, activeIcon: PersonFill },
    {
        key: 'activity',
        label: 'Activity',
        href: '/activity',
        icon: ClockArrowRotateLeft,
        activeIcon: ClockFill,
    },
    { key: 'settings', label: 'Settings', href: '/settings', icon: Gear, activeIcon: Gear },
];

export function isActive(destination: Destination, url: string) {
    const path = url.split('?')[0];
    return destination.href === '/' ? path === '/' : path.startsWith(destination.href);
}

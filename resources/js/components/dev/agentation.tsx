import { lazy, Suspense } from 'react';

// Loaded on demand so production pages never download the toolbar.
const Toolbar = lazy(() => import('agentation').then((module) => ({ default: module.Agentation })));

export function Agentation() {
    return (
        <Suspense fallback={null}>
            <Toolbar appName="Gainsmith" />
        </Suspense>
    );
}

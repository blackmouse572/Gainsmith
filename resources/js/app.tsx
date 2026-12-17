import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { Agentation } from './components/dev/agentation';
import './lib/echo';

void createInertiaApp<{ agentation?: boolean }>({
    serverHead: true,
    progress: {
        color: '#E33A1C',
    },
    withApp: (app, { ssr, page }) =>
        !ssr && (import.meta.env.DEV || page.props.agentation) ? (
            <>
                {app}
                <Agentation />
            </>
        ) : (
            app
        ),
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}

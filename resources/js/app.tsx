import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import './lib/echo';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#E33A1C',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}

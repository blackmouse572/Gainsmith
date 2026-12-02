import { configureEcho } from '@laravel/echo-react';

/** Broadcasting reaches the page only when a Reverb key is set; otherwise pages poll while work is pending. */
export const liveUpdates = Boolean(import.meta.env.VITE_REVERB_APP_KEY);

if (liveUpdates) {
    configureEcho({ broadcaster: 'reverb', namespace: false });
}

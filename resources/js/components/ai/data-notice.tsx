import { Card, CardContent, CardHeader, CardKicker, CardTitle } from '@/components/ui/card';

import { type Provider, providers } from './types';

/** What leaves Gainsmith, and where it goes (ADR 0001). */
export function DataNotice({ provider }: { provider: Provider }) {
    const { name, privacyUrl } = providers[provider];

    return (
        <Card>
            <CardHeader>
                <CardKicker>Your data</CardKicker>
            </CardHeader>
            <CardContent className="flex flex-col gap-1.5">
                <CardTitle className="text-lg">What gets sent to {name}</CardTitle>
                <p className="text-sm text-muted-foreground">
                    Your messages, meal photos and the Context needed to answer them. Your key stays encrypted on our
                    server. Read{' '}
                    <a href={privacyUrl} target="_blank" rel="noreferrer" className="underline underline-offset-2">
                        {name}'s privacy policy
                    </a>
                    {provider === 'open_router' &&
                        ", and turn off prompt logging in OpenRouter's settings to keep providers from storing it"}
                    .
                </p>
            </CardContent>
        </Card>
    );
}

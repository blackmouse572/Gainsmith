import { Link } from '@inertiajs/react';

import { IconStack } from '@/components/app/icon-stack';
import { Button } from '@/components/ui/button';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <>
            <main className="flex min-h-dvh flex-col items-center justify-center gap-3 px-6 text-center">
                <IconStack size="sm" />
                <p className="font-display text-3xl font-semibold tracking-tight">{error.status}</p>
                <p className="text-sm text-muted-foreground">{error.message}</p>
                <Button variant="outline" size="sm" className="mt-2" render={<Link href="/" />}>
                    Back to the Thread
                </Button>
            </main>
        </>
    );
}

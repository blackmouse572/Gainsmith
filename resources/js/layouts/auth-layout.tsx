import type { ReactNode } from 'react';

import { BrandMark } from '@/components/app/brand-mark';

/** An Unsplash photo, hotlinked as Unsplash's guidelines ask, with its photographer credited. */
export interface AuthPhoto {
    id: string;
    alt: string;
    author: string;
    authorUrl: string;
}

const UTM = 'utm_source=gainsmith&utm_medium=referral';

/**
 * Register and log in. On a phone the form fills the screen with its actions pinned to the bottom (D2).
 * From `lg` the page splits in half: the form on the left, a gym photo on the right.
 */
export function AuthLayout({
    title,
    description,
    photo,
    children,
}: {
    title: string;
    description: string;
    photo: AuthPhoto;
    children: ReactNode;
}) {
    return (
        <div className="grid min-h-dvh lg:grid-cols-2">
            <main className="flex flex-col px-5 pt-14 pb-8 sm:justify-center sm:py-12">
                <div className="mx-auto flex w-full max-w-sm flex-1 flex-col sm:flex-none">
                    <div className="flex items-center gap-2.5 font-display text-lg font-bold tracking-tight">
                        <BrandMark className="size-7" />
                        Gainsmith
                    </div>
                    <h1 className="mt-10 font-display text-3xl leading-tight font-bold tracking-tight">{title}</h1>
                    <p className="mt-2.5 text-base text-muted-foreground">{description}</p>
                    {children}
                </div>
            </main>

            <aside className="sticky top-0 hidden h-dvh p-2 lg:block">
                <figure className="relative size-full overflow-hidden rounded-2xl bg-muted">
                    <img
                        src={`https://images.unsplash.com/photo-${photo.id}?auto=format&fit=crop&w=1400&q=80`}
                        srcSet={[960, 1400, 2000]
                            .map(
                                (w) =>
                                    `https://images.unsplash.com/photo-${photo.id}?auto=format&fit=crop&w=${w}&q=80 ${w}w`,
                            )
                            .join(', ')}
                        sizes="50vw"
                        alt={photo.alt}
                        className="size-full object-cover"
                    />
                    <figcaption className="absolute inset-x-0 bottom-0 bg-linear-to-t from-black/60 to-transparent px-5 pt-16 pb-4 text-xs text-white/80">
                        Photo by{' '}
                        <a href={`${photo.authorUrl}?${UTM}`} className="text-white underline underline-offset-2">
                            {photo.author}
                        </a>{' '}
                        on{' '}
                        <a href={`https://unsplash.com/?${UTM}`} className="text-white underline underline-offset-2">
                            Unsplash
                        </a>
                    </figcaption>
                </figure>
            </aside>
        </div>
    );
}

/** The form's submit button and the link to the other auth page, pushed to the bottom of the screen on phones. */
export function AuthActions({ children }: { children: ReactNode }) {
    return (
        <>
            <div className="min-h-10 flex-1 sm:flex-none" />
            <div className="flex flex-col items-center gap-3">{children}</div>
        </>
    );
}

export function AuthSwitch({ prompt, children }: { prompt: string; children: ReactNode }) {
    return (
        <p className="flex items-center gap-0.5 text-sm text-muted-foreground">
            {prompt}
            {children}
        </p>
    );
}

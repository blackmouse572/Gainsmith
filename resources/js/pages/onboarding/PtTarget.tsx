import { Form, Link } from '@inertiajs/react';

import { ListRow } from '@/components/app/list-row';
import { OnboardingHeader, type OnboardingProgress } from '@/components/onboarding/onboarding-header';
import { Button, buttonVariants } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { OnboardingActions, OnboardingLayout } from '@/layouts/onboarding-layout';
import { cn } from '@/lib/utils';

export default function PtTarget({ progress }: { progress: OnboardingProgress }) {
    return (
        <OnboardingLayout>
            <OnboardingHeader
                progress={progress}
                back="/onboarding/daily-target"
                title="Use your PT's numbers"
                subtitle="We'll follow your PT instead of our estimate. Your Weekly Review still checks the pace."
            />

            <Form action="/onboarding/daily-target/pt" method="post" noValidate className="mt-6 flex flex-1 flex-col">
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-[18px]">
                            <Field
                                label="Calories a day"
                                name="calories"
                                unit="kcal"
                                inputMode="numeric"
                                autoFocus
                                error={errors.calories}
                            />
                            <Field
                                label="Protein a day"
                                name="protein_g"
                                unit="g"
                                inputMode="numeric"
                                error={errors.protein_g}
                            />
                            <ListRow
                                title="Daily Target from your PT"
                                meta="Marked PT in Context. Weekly Reviews flag your pace but never change it on their own."
                                trailing="PT"
                            />
                        </div>

                        <OnboardingActions>
                            <Link
                                href="/onboarding/daily-target"
                                className={cn(buttonVariants({ variant: 'ghost', size: 'lg' }), 'w-auto px-8')}
                            >
                                Cancel
                            </Link>
                            <Button type="submit" size="lg" className="flex-1" disabled={processing}>
                                Use these
                            </Button>
                        </OnboardingActions>
                    </>
                )}
            </Form>
        </OnboardingLayout>
    );
}

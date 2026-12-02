import { Form, Link } from '@inertiajs/react';

import { Button, buttonVariants } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { AuthActions, AuthLayout, AuthSwitch, type AuthPhoto } from '@/layouts/auth-layout';

const photo: AuthPhoto = {
    id: '1766287453186-4d47a231376e',
    alt: 'A loaded barbell resting on a dark gym floor',
    author: 'Rodrigo Rodrigues',
    authorUrl: 'https://unsplash.com/@wolfart32',
};

export default function Register() {
    return (
        <AuthLayout
            photo={photo}
            title="Create your account"
            description="Tell it what you ate and lifted. It does the counting and keeps you on pace to gain."
        >
            <Form
                action="/register"
                method="post"
                noValidate
                resetOnError={['password']}
                className="mt-8 flex flex-1 flex-col"
            >
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-[18px]">
                            <Field
                                label="Name"
                                name="name"
                                autoComplete="name"
                                autoFocus
                                required
                                error={errors.name}
                            />
                            <Field
                                label="Email"
                                name="email"
                                type="email"
                                autoComplete="email"
                                required
                                error={errors.email}
                            />
                            <Field
                                label="Password"
                                name="password"
                                type="password"
                                autoComplete="new-password"
                                required
                                hint="At least 8 characters."
                                error={errors.password}
                            />
                        </div>

                        <AuthActions>
                            <Button type="submit" size="lg" disabled={processing}>
                                Create account
                            </Button>
                            <AuthSwitch prompt="Already have an account?">
                                <Link href="/login" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                                    Log in
                                </Link>
                            </AuthSwitch>
                        </AuthActions>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

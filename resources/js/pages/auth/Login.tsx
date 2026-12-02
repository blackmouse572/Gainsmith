import { Form, Link } from '@inertiajs/react';

import { Button, buttonVariants } from '@/components/ui/button';
import { Field } from '@/components/ui/field';
import { AuthActions, AuthLayout, AuthSwitch, type AuthPhoto } from '@/layouts/auth-layout';

const photo: AuthPhoto = {
    id: '1589579234096-25cb6b83e021',
    alt: 'A barbell loaded with a red plate on a gym floor',
    author: 'Nathan Dumlao',
    authorUrl: 'https://unsplash.com/@nate_dumlao',
};

export default function Login() {
    return (
        <AuthLayout photo={photo} title="Welcome back" description="Log in to pick up today's Thread.">
            <Form
                action="/login"
                method="post"
                noValidate
                resetOnError={['password']}
                className="mt-8 flex flex-1 flex-col"
            >
                {({ errors, processing }) => (
                    <>
                        <div className="flex flex-col gap-[18px]">
                            <Field
                                label="Email"
                                name="email"
                                type="email"
                                autoComplete="username"
                                autoFocus
                                required
                                error={errors.email}
                            />
                            <Field
                                label="Password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                required
                                error={errors.password}
                            />
                            <label className="flex w-fit cursor-pointer items-center gap-2 text-sm">
                                <input type="checkbox" name="remember" className="size-4 accent-primary" />
                                Remember me
                            </label>
                        </div>

                        <AuthActions>
                            <Button type="submit" size="lg" disabled={processing}>
                                Log in
                            </Button>
                            <AuthSwitch prompt="New to Gainsmith?">
                                <Link href="/register" className={buttonVariants({ variant: 'ghost', size: 'sm' })}>
                                    Create account
                                </Link>
                            </AuthSwitch>
                        </AuthActions>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

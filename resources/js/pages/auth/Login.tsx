import { Form, Head, Link } from '@inertiajs/react';

import { Button, Field, Input } from '../../components/ui';
import AuthLayout from '../../layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout title="Welcome back" subtitle="Sign in to your diagrams">
            <Head title="Log in" />
            <Form action="/login" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" error={errors.email}>
                            <Input type="email" name="email" autoComplete="email" required autoFocus />
                        </Field>
                        <Field label="Password" error={errors.password}>
                            <Input type="password" name="password" autoComplete="current-password" required />
                        </Field>
                        <label className="flex items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                            <input type="checkbox" name="remember" value="true" className="rounded" /> Remember me
                        </label>
                        <Button disabled={processing} className="py-2">
                            Log in
                        </Button>
                        <p className="text-center text-sm text-zinc-600 dark:text-zinc-400">
                            No account?{' '}
                            <Link href="/register" className="font-medium text-teal-700 hover:underline">
                                Create one
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

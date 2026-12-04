import { Form, Head, Link } from '@inertiajs/react';

import { Button, Field, Input } from '../../components/ui';
import AuthLayout from '../../layouts/AuthLayout';

export default function Register() {
    return (
        <AuthLayout title="Create your account" subtitle="Design database schemas together">
            <Head title="Register" />
            <Form action="/register" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" error={errors.name}>
                            <Input name="name" autoComplete="name" required autoFocus />
                        </Field>
                        <Field label="Email" error={errors.email}>
                            <Input type="email" name="email" autoComplete="email" required />
                        </Field>
                        <Field label="Password" error={errors.password}>
                            <Input type="password" name="password" autoComplete="new-password" required />
                        </Field>
                        <Field label="Confirm password" error={errors.password_confirmation}>
                            <Input type="password" name="password_confirmation" autoComplete="new-password" required />
                        </Field>
                        <Button disabled={processing} className="py-2">
                            Create account
                        </Button>
                        <p className="text-center text-sm text-zinc-600 dark:text-zinc-400">
                            Already registered?{' '}
                            <Link href="/login" className="font-medium text-teal-700 hover:underline">
                                Log in
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

import { Form, Head, usePage } from '@inertiajs/react';

import { Button, Field, Input } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

export default function Profile() {
    const user = usePage<SharedProps>().props.auth.user!;

    return (
        <AppLayout>
            <Head title="Profile settings" />
            <div className="mx-auto flex max-w-xl flex-col gap-10 px-4 py-6 md:px-8 md:py-8">
                <section className="flex flex-col gap-4">
                    <div>
                        <h1 className="text-xl font-semibold tracking-tight">Profile</h1>
                        <p className="text-sm text-zinc-600 dark:text-zinc-400">
                            Your name shows on your cursor and avatar for collaborators.
                        </p>
                    </div>
                    <Form action="/settings/profile" method="put" className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name}>
                                    <Input name="name" defaultValue={user.name} autoComplete="name" required />
                                </Field>
                                <Field label="Email" error={errors.email}>
                                    <Input
                                        name="email"
                                        type="email"
                                        defaultValue={user.email}
                                        autoComplete="email"
                                        required
                                    />
                                </Field>
                                <Button disabled={processing} className="self-start">
                                    Save profile
                                </Button>
                            </>
                        )}
                    </Form>
                </section>

                <section className="flex flex-col gap-4 border-t border-zinc-200 pt-8 dark:border-zinc-800">
                    <div>
                        <h2 className="text-lg font-semibold tracking-tight">Password</h2>
                        <p className="text-sm text-zinc-600 dark:text-zinc-400">
                            Enter your current password to set a new one.
                        </p>
                    </div>
                    <Form action="/settings/password" method="put" resetOnSuccess className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Current password" error={errors.current_password}>
                                    <Input
                                        name="current_password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                    />
                                </Field>
                                <Field label="New password" error={errors.password}>
                                    <Input name="password" type="password" autoComplete="new-password" required />
                                </Field>
                                <Field label="Confirm new password" error={errors.password_confirmation}>
                                    <Input
                                        name="password_confirmation"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </Field>
                                <Button disabled={processing} className="self-start">
                                    Change password
                                </Button>
                            </>
                        )}
                    </Form>
                </section>
            </div>
        </AppLayout>
    );
}

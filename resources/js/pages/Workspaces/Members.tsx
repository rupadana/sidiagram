import { Form, Head, Link, router } from '@inertiajs/react';
import { ArrowLeft, Trash2 } from 'lucide-react';

import { Avatar, Button, Field, IconButton, Input, Select } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { Member } from '../../types';
import { roles } from '../../types';

interface Props {
    workspace: { id: number; name: string };
    members: Member[];
    canManage: boolean;
    canDelete: boolean;
}

export default function Members({ workspace, members, canManage, canDelete }: Props) {
    const base = `/workspaces/${workspace.id}`;

    return (
        <AppLayout>
            <Head title={`${workspace.name} · Members`} />
            <div className="mx-auto flex max-w-3xl flex-col gap-8 px-8 py-8">
                <div>
                    <Link
                        href="/"
                        className="inline-flex items-center gap-1 text-sm text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-white"
                    >
                        <ArrowLeft className="size-4" /> Back
                    </Link>
                    <h1 className="mt-2 text-xl font-semibold tracking-tight">{workspace.name}</h1>
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">
                        Workspace roles apply to every diagram inside. Owners and admins manage members; editors create
                        and edit diagrams; viewers read only.
                    </p>
                </div>

                {canManage && (
                    <Form
                        action={`${base}/members`}
                        method="post"
                        resetOnSuccess
                        className="flex flex-wrap items-end gap-3 sm:flex-nowrap"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="min-w-48 flex-1">
                                    <Field label="Add member by email" error={errors.email}>
                                        <Input type="email" name="email" placeholder="teammate@company.com" required />
                                    </Field>
                                </div>
                                <Select name="role" aria-label="Role" defaultValue="editor" className="w-32 capitalize">
                                    {roles.map((role) => (
                                        <option key={role} value={role}>
                                            {role}
                                        </option>
                                    ))}
                                </Select>
                                <Button disabled={processing} className="py-2">
                                    Add
                                </Button>
                            </>
                        )}
                    </Form>
                )}

                <ul className="divide-y divide-zinc-200 rounded-2xl ring-1 ring-zinc-200 dark:divide-zinc-800 dark:ring-zinc-800">
                    {members.map((member) => (
                        <li key={member.id} className="flex items-center gap-3 px-4 py-3">
                            <Avatar name={member.user.name} />
                            <div className="min-w-0 flex-1">
                                <p className="truncate text-sm font-medium">{member.user.name}</p>
                                <p className="truncate text-xs text-zinc-600 dark:text-zinc-400">{member.user.email}</p>
                            </div>
                            {canManage ? (
                                <Select
                                    value={member.role}
                                    onChange={(e) =>
                                        router.put(
                                            `${base}/members/${member.id}`,
                                            { role: e.target.value },
                                            { preserveScroll: true },
                                        )
                                    }
                                    aria-label={`Role for ${member.user.name}`}
                                    className="w-32 capitalize"
                                >
                                    {roles.map((role) => (
                                        <option key={role} value={role}>
                                            {role}
                                        </option>
                                    ))}
                                </Select>
                            ) : (
                                <span className="text-sm text-zinc-600 dark:text-zinc-400 capitalize">
                                    {member.role}
                                </span>
                            )}
                            {canManage && (
                                <IconButton
                                    onClick={() =>
                                        router.delete(`${base}/members/${member.id}`, { preserveScroll: true })
                                    }
                                    label={`Remove ${member.user.name}`}
                                    className="hover:bg-red-50 hover:text-red-700 dark:hover:bg-red-950 dark:hover:text-red-400"
                                >
                                    <Trash2 className="size-4" />
                                </IconButton>
                            )}
                        </li>
                    ))}
                </ul>

                {canDelete && (
                    <div className="flex items-center justify-between rounded-2xl p-4 ring-1 ring-red-200 dark:ring-red-900">
                        <div>
                            <p className="text-sm font-medium">Delete workspace</p>
                            <p className="text-xs text-zinc-600 dark:text-zinc-400">
                                Deletes every diagram in it. This can't be undone.
                            </p>
                        </div>
                        <Button
                            variant="danger"
                            onClick={() =>
                                confirm(`Delete ${workspace.name} and all its diagrams?`) && router.delete(base)
                            }
                        >
                            Delete
                        </Button>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}

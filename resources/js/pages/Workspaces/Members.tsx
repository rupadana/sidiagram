import { Form, Head, Link, router } from '@inertiajs/react';
import { ArrowLeft, Trash2 } from 'lucide-react';

import { Avatar, Button, Field, IconButton, Input, Select } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { Role, SectionAccess, WorkspaceMember } from '../../types';

interface Props {
    workspace: { id: number; name: string };
    members: WorkspaceMember[];
    canManage: boolean;
    canDelete: boolean;
}

// Viewer and editor are both "Member" here: what a member may do comes from the per-section access instead.
const memberRoles: { value: Role; label: string }[] = [
    { value: 'editor', label: 'Member' },
    { value: 'admin', label: 'Admin' },
    { value: 'owner', label: 'Owner' },
];

const accessLevels: { value: SectionAccess; label: string }[] = [
    { value: 'none', label: 'No access' },
    { value: 'view', label: 'View' },
    { value: 'edit', label: 'Edit' },
];

const sections = [
    { key: 'diagrams_access', label: 'Diagrams' },
    { key: 'drawings_access', label: 'Drawings' },
] as const;

const isMember = (role: Role) => role === 'viewer' || role === 'editor';

function Options({ items }: { items: { value: string; label: string }[] }) {
    return items.map((item) => (
        <option key={item.value} value={item.value}>
            {item.label}
        </option>
    ));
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
                        Owners and admins manage members and can do everything. For each member, choose whether they can
                        see Diagrams and Drawings, and whether they can edit them.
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
                                <Select name="role" aria-label="Role" defaultValue="editor" className="w-28">
                                    <Options items={memberRoles} />
                                </Select>
                                {sections.map((section) => (
                                    <Field key={section.key} label={section.label}>
                                        <Select name={section.key} defaultValue="view" className="w-32">
                                            <Options items={accessLevels} />
                                        </Select>
                                    </Field>
                                ))}
                                <Button disabled={processing} className="py-2">
                                    Add
                                </Button>
                            </>
                        )}
                    </Form>
                )}

                <ul className="divide-y divide-zinc-200 rounded-2xl ring-1 ring-zinc-200 dark:divide-zinc-800 dark:ring-zinc-800">
                    {members.map((member) => (
                        <li key={member.id} className="flex flex-wrap items-center gap-3 px-4 py-3">
                            <Avatar name={member.user.name} />
                            <div className="min-w-0 flex-1">
                                <p className="truncate text-sm font-medium">{member.user.name}</p>
                                <p className="truncate text-xs text-zinc-600 dark:text-zinc-400">{member.user.email}</p>
                            </div>
                            <MemberAccessControls base={base} member={member} canManage={canManage} />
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

function MemberAccessControls({
    base,
    member,
    canManage,
}: {
    base: string;
    member: WorkspaceMember;
    canManage: boolean;
}) {
    const label = (value: string, items: { value: string; label: string }[]) =>
        items.find((item) => item.value === value)?.label ?? value;
    const save = (patch: Partial<Pick<WorkspaceMember, 'role' | 'diagrams_access' | 'drawings_access'>>) =>
        router.put(
            `${base}/members/${member.id}`,
            {
                role: member.role,
                diagrams_access: member.diagrams_access,
                drawings_access: member.drawings_access,
                ...patch,
            },
            { preserveScroll: true },
        );
    const role = isMember(member.role) ? 'editor' : member.role;

    if (!canManage) {
        return (
            <span className="text-sm text-zinc-600 dark:text-zinc-400">
                {isMember(member.role)
                    ? sections
                          .map((section) => `${section.label}: ${label(member[section.key], accessLevels)}`)
                          .join(' · ')
                    : `${label(role, memberRoles)} · Full access`}
            </span>
        );
    }

    return (
        <div className="flex flex-wrap items-center gap-2">
            {isMember(member.role) ? (
                sections.map((section) => (
                    <Select
                        key={section.key}
                        value={member[section.key]}
                        onChange={(e) => save({ [section.key]: e.target.value as SectionAccess })}
                        aria-label={`${section.label} access for ${member.user.name}`}
                        className="w-48"
                    >
                        {accessLevels.map((level) => (
                            <option key={level.value} value={level.value}>
                                {section.label}: {level.label}
                            </option>
                        ))}
                    </Select>
                ))
            ) : (
                <span className="text-sm text-zinc-600 dark:text-zinc-400">Full access</span>
            )}
            <Select
                value={role}
                onChange={(e) => save({ role: e.target.value as Role })}
                aria-label={`Role for ${member.user.name}`}
                className="w-28"
            >
                <Options items={memberRoles} />
            </Select>
        </div>
    );
}

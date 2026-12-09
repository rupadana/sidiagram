import { Form, router } from '@inertiajs/react';
import { Trash2 } from 'lucide-react';

import type { Member } from '../types';
import { roles } from '../types';
import { Avatar, Button, Field, IconButton, Input, Select } from './ui';

/** Invite people to one document; `base` is the document's URL, e.g. `/diagrams/1`. */
export default function ShareForm({ base, members }: { base: string; members: Member[] }) {
    const shareable = roles.filter((role) => role !== 'owner');

    return (
        <div className="flex flex-col gap-5">
            <Form
                action={`${base}/members`}
                method="post"
                resetOnSuccess
                className="flex flex-wrap items-end gap-2 sm:flex-nowrap"
            >
                {({ errors, processing }) => (
                    <>
                        <div className="min-w-48 flex-1">
                            <Field label="Invite by email" error={errors.email}>
                                <Input type="email" name="email" placeholder="teammate@company.com" required />
                            </Field>
                        </div>
                        <Select name="role" aria-label="Role" defaultValue="viewer" className="w-28 capitalize">
                            {shareable.map((role) => (
                                <option key={role} value={role}>
                                    {role}
                                </option>
                            ))}
                        </Select>
                        <Button disabled={processing} className="py-2">
                            Invite
                        </Button>
                    </>
                )}
            </Form>
            <p className="text-xs text-zinc-600 dark:text-zinc-400">
                Workspace members already have access through their workspace role. People you invite here see it under
                Shared with me.
            </p>
            <ul className="flex flex-col gap-2">
                {members.map((member) => (
                    <li key={member.id} className="flex items-center gap-3">
                        <Avatar name={member.user.name} />
                        <div className="min-w-0 flex-1">
                            <p className="truncate text-sm font-medium">{member.user.name}</p>
                            <p className="truncate text-xs text-zinc-600 dark:text-zinc-400">{member.user.email}</p>
                        </div>
                        {member.role === 'owner' ? (
                            <span className="text-xs text-zinc-600 dark:text-zinc-400">Owner</span>
                        ) : (
                            <>
                                <Select
                                    value={member.role}
                                    onChange={(e) =>
                                        router.put(
                                            `${base}/members/${member.id}`,
                                            { role: e.target.value },
                                            { preserveState: true },
                                        )
                                    }
                                    aria-label={`Role for ${member.user.name}`}
                                    className="w-28 capitalize"
                                >
                                    {shareable.map((role) => (
                                        <option key={role} value={role}>
                                            {role}
                                        </option>
                                    ))}
                                </Select>
                                <IconButton
                                    onClick={() =>
                                        router.delete(`${base}/members/${member.id}`, {
                                            preserveState: true,
                                        })
                                    }
                                    label={`Remove ${member.user.name}`}
                                    className="hover:text-red-700 dark:hover:text-red-400"
                                >
                                    <Trash2 className="size-4" />
                                </IconButton>
                            </>
                        )}
                    </li>
                ))}
            </ul>
        </div>
    );
}

import { Form, Head, Link, router } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Preview, ViewToggle, useListView } from '../../components/ListView';
import { Button, Field, IconButton, Input, Modal } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { ago } from '../../lib/time';
import type { DrawingSummary, Role } from '../../types';

interface WorkspaceItem {
    id: number;
    name: string;
    role: Role;
    drawings: DrawingSummary[];
}

const canEdit = (role: Role) => role !== 'viewer';
const canDelete = (role: Role) => role === 'admin' || role === 'owner';

export default function Index({ workspaces }: { workspaces: WorkspaceItem[] }) {
    const [creatingIn, setCreatingIn] = useState<WorkspaceItem | null>(null);
    const [renaming, setRenaming] = useState<DrawingSummary | null>(null);
    const [view, choose] = useListView('drawings.view');

    return (
        <AppLayout>
            <Head title="Drawings" />
            <div className="mx-auto flex max-w-6xl flex-col gap-10 px-4 py-6 md:px-8 md:py-8">
                {workspaces.length === 0 && (
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">
                        You are not in any workspace yet. Create one from the workspace menu in the sidebar.
                    </p>
                )}

                {workspaces.map((workspace) => (
                    <section key={workspace.id} className="flex flex-col gap-4">
                        <header className="flex flex-wrap items-center justify-between gap-3">
                            <div>
                                <h2 className="text-lg font-semibold tracking-tight">{workspace.name}</h2>
                                <p className="text-xs text-zinc-600 capitalize dark:text-zinc-400">
                                    Your role: {workspace.role}
                                </p>
                            </div>
                            <div className="flex items-center gap-2">
                                {workspace.drawings.length > 0 && <ViewToggle view={view} onChange={choose} />}
                                {canEdit(workspace.role) && (
                                    <Button onClick={() => setCreatingIn(workspace)}>
                                        <Plus className="size-4" /> New drawing
                                    </Button>
                                )}
                            </div>
                        </header>

                        {workspace.drawings.length === 0 ? (
                            <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-zinc-400 p-6 text-sm dark:border-zinc-600">
                                <p className="text-zinc-600 dark:text-zinc-400">
                                    {canEdit(workspace.role)
                                        ? 'No drawings yet. Sketch flows, wireframes or architecture with Excalidraw.'
                                        : 'No drawings yet. Ask an editor or admin to create one.'}
                                </p>
                                {canEdit(workspace.role) && (
                                    <Button onClick={() => setCreatingIn(workspace)}>
                                        <Plus className="size-4" /> New drawing
                                    </Button>
                                )}
                            </div>
                        ) : view === 'grid' ? (
                            <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                                {workspace.drawings.map((drawing) => (
                                    <li
                                        key={drawing.id}
                                        className="flex flex-col overflow-hidden rounded-xl bg-white ring-1 ring-zinc-200 hover:ring-zinc-400 dark:bg-zinc-900 dark:ring-zinc-800 dark:hover:ring-zinc-600"
                                    >
                                        <Link
                                            href={`/drawings/${drawing.id}`}
                                            className="block border-b border-zinc-200 dark:border-zinc-800"
                                            aria-label={`Open ${drawing.name}`}
                                        >
                                            <Preview
                                                src={`/drawings/${drawing.id}/preview?v=${encodeURIComponent(drawing.updated_at)}`}
                                            />
                                        </Link>
                                        <div className="flex items-center gap-1 py-2 pr-2 pl-4">
                                            <Link href={`/drawings/${drawing.id}`} className="min-w-0 flex-1 py-1">
                                                <span className="block truncate text-sm font-medium">
                                                    {drawing.name}
                                                </span>
                                                <span
                                                    className="block text-xs text-zinc-600 dark:text-zinc-400"
                                                    title={new Date(drawing.updated_at).toLocaleString()}
                                                >
                                                    Updated {ago(drawing.updated_at)}
                                                </span>
                                            </Link>
                                            <Actions
                                                drawing={drawing}
                                                role={workspace.role}
                                                onRename={() => setRenaming(drawing)}
                                            />
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        ) : (
                            <ul className="divide-y divide-zinc-200 overflow-hidden rounded-xl ring-1 ring-zinc-200 dark:divide-zinc-800 dark:ring-zinc-800">
                                {workspace.drawings.map((drawing) => (
                                    <li
                                        key={drawing.id}
                                        className="flex items-center gap-1 bg-white pr-2 hover:bg-zinc-50 dark:bg-zinc-900 dark:hover:bg-zinc-800"
                                    >
                                        <Link
                                            href={`/drawings/${drawing.id}`}
                                            className="flex min-h-11 min-w-0 flex-1 flex-wrap items-baseline justify-between gap-x-4 gap-y-1 px-4 py-3"
                                        >
                                            <span className="truncate text-sm font-medium">{drawing.name}</span>
                                            <span
                                                className="text-xs text-zinc-600 dark:text-zinc-400"
                                                title={new Date(drawing.updated_at).toLocaleString()}
                                            >
                                                Updated {ago(drawing.updated_at)}
                                            </span>
                                        </Link>
                                        <Actions
                                            drawing={drawing}
                                            role={workspace.role}
                                            onRename={() => setRenaming(drawing)}
                                        />
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                ))}
            </div>

            <Modal
                open={creatingIn !== null}
                onClose={() => setCreatingIn(null)}
                title={`New drawing in ${creatingIn?.name ?? ''}`}
            >
                {creatingIn && (
                    <Form
                        action={`/workspaces/${creatingIn.id}/drawings`}
                        method="post"
                        className="flex flex-col gap-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name}>
                                    <Input name="name" placeholder="e.g. Checkout flow" required autoFocus />
                                </Field>
                                <Button disabled={processing}>{processing ? 'Creating…' : 'Create drawing'}</Button>
                            </>
                        )}
                    </Form>
                )}
            </Modal>

            <Modal open={renaming !== null} onClose={() => setRenaming(null)} title="Rename drawing">
                {renaming && (
                    <Form
                        action={`/drawings/${renaming.id}`}
                        method="put"
                        onSuccess={() => setRenaming(null)}
                        className="flex flex-col gap-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name}>
                                    <Input name="name" defaultValue={renaming.name} required autoFocus />
                                </Field>
                                <Button disabled={processing}>{processing ? 'Saving…' : 'Save'}</Button>
                            </>
                        )}
                    </Form>
                )}
            </Modal>
        </AppLayout>
    );
}

function Actions({ drawing, role, onRename }: { drawing: DrawingSummary; role: Role; onRename: () => void }) {
    return (
        <>
            {canEdit(role) && (
                <IconButton onClick={onRename} label={`Rename ${drawing.name}`}>
                    <Pencil className="size-4" />
                </IconButton>
            )}
            {canDelete(role) && (
                <IconButton
                    onClick={() =>
                        confirm(`Delete ${drawing.name}? This cannot be undone.`) &&
                        router.delete(`/drawings/${drawing.id}`)
                    }
                    label={`Delete ${drawing.name}`}
                    className="hover:text-red-700 dark:hover:text-red-400"
                >
                    <Trash2 className="size-4" />
                </IconButton>
            )}
        </>
    );
}

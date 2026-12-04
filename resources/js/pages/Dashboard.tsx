import { Form, Head, Link } from '@inertiajs/react';
import { FolderPlus, Plus, Users } from 'lucide-react';
import { useState } from 'react';

import { Button, Field, IconButton, Input, Modal, buttonClass } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import type { DiagramSummary, Role } from '../types';

interface WorkspaceItem {
    id: number;
    name: string;
    role: Role;
    diagrams: DiagramSummary[];
}

interface Props {
    workspaces: WorkspaceItem[];
    shared: DiagramSummary[];
}

export default function Dashboard({ workspaces, shared }: Props) {
    const [creatingIn, setCreatingIn] = useState<WorkspaceItem | null>(null);
    const [newWorkspace, setNewWorkspace] = useState(false);

    const sidebar = (
        <div className="flex flex-col gap-1">
            <div className="flex items-center justify-between px-3 py-1">
                <h2 className="text-sm font-medium text-zinc-600 dark:text-zinc-400">Workspaces</h2>
                <IconButton onClick={() => setNewWorkspace(true)} label="New workspace">
                    <Plus className="size-4" />
                </IconButton>
            </div>
            {workspaces.map((workspace) => (
                <a
                    key={workspace.id}
                    href={`#workspace-${workspace.id}`}
                    className="flex min-h-11 items-center justify-between rounded-lg px-3 py-1.5 text-sm text-zinc-600 md:min-h-0 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-800/60"
                >
                    <span className="truncate">{workspace.name}</span>
                    <span className="text-xs text-zinc-500 dark:text-zinc-400">{workspace.diagrams.length}</span>
                </a>
            ))}
        </div>
    );

    return (
        <AppLayout sidebar={sidebar}>
            <Head title="Diagrams" />
            <div className="mx-auto flex max-w-4xl flex-col gap-10 px-4 py-6 md:px-8 md:py-8">
                {workspaces.map((workspace) => (
                    <section key={workspace.id} id={`workspace-${workspace.id}`} className="flex flex-col gap-4">
                        <header className="flex flex-wrap items-center justify-between gap-3">
                            <div>
                                <h2 className="text-lg font-semibold tracking-tight">{workspace.name}</h2>
                                <p className="text-xs text-zinc-600 dark:text-zinc-400 capitalize">
                                    Your role: {workspace.role}
                                </p>
                            </div>
                            <div className="flex items-center gap-2">
                                <Link href={`/workspaces/${workspace.id}/members`} className={buttonClass('secondary')}>
                                    <Users className="size-4" /> Members
                                </Link>
                                {workspace.role !== 'viewer' && (
                                    <Button onClick={() => setCreatingIn(workspace)}>
                                        <Plus className="size-4" /> New diagram
                                    </Button>
                                )}
                            </div>
                        </header>
                        <DiagramList
                            diagrams={workspace.diagrams}
                            onCreate={workspace.role !== 'viewer' ? () => setCreatingIn(workspace) : undefined}
                        />
                    </section>
                ))}

                {shared.length > 0 && (
                    <section className="flex flex-col gap-4">
                        <h2 className="text-lg font-semibold tracking-tight">Shared with me</h2>
                        <DiagramList diagrams={shared} />
                    </section>
                )}
            </div>

            <Modal
                open={creatingIn !== null}
                onClose={() => setCreatingIn(null)}
                title={`New diagram in ${creatingIn?.name ?? ''}`}
            >
                {creatingIn && (
                    <Form
                        action={`/workspaces/${creatingIn.id}/diagrams`}
                        method="post"
                        className="flex flex-col gap-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name}>
                                    <Input name="name" placeholder="e.g. Billing schema" required autoFocus />
                                </Field>
                                <Button disabled={processing}>Create diagram</Button>
                            </>
                        )}
                    </Form>
                )}
            </Modal>

            <Modal open={newWorkspace} onClose={() => setNewWorkspace(false)} title="New workspace">
                <Form
                    action="/workspaces"
                    method="post"
                    onSuccess={() => setNewWorkspace(false)}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Name" error={errors.name}>
                                <Input name="name" placeholder="e.g. Platform team" required autoFocus />
                            </Field>
                            <Button disabled={processing}>
                                <FolderPlus className="size-4" /> Create workspace
                            </Button>
                        </>
                    )}
                </Form>
            </Modal>
        </AppLayout>
    );
}

function DiagramList({ diagrams, onCreate }: { diagrams: DiagramSummary[]; onCreate?: () => void }) {
    if (diagrams.length === 0) {
        return (
            <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-zinc-400 p-6 text-sm dark:border-zinc-600">
                <p className="text-zinc-600 dark:text-zinc-400">
                    {onCreate
                        ? 'This workspace has no diagrams yet. A new diagram starts with a sample schema you can edit.'
                        : 'This workspace has no diagrams yet. Ask an editor or admin to create one.'}
                </p>
                {onCreate && (
                    <Button onClick={onCreate}>
                        <Plus className="size-4" /> New diagram
                    </Button>
                )}
            </div>
        );
    }

    return (
        <ul className="divide-y divide-zinc-200 overflow-hidden rounded-xl ring-1 ring-zinc-200 dark:divide-zinc-800 dark:ring-zinc-800">
            {diagrams.map((diagram) => (
                <li key={diagram.id}>
                    <Link
                        href={`/diagrams/${diagram.id}`}
                        className="flex min-h-11 flex-wrap items-baseline justify-between gap-x-4 gap-y-1 bg-white px-4 py-3 hover:bg-zinc-50 active:bg-zinc-100 dark:bg-zinc-900 dark:hover:bg-zinc-800 dark:active:bg-zinc-700"
                    >
                        <span className="truncate text-sm font-medium">{diagram.name}</span>
                        <span className="text-xs text-zinc-600 dark:text-zinc-400">
                            Updated {new Date(diagram.updated_at).toLocaleString()}
                        </span>
                    </Link>
                </li>
            ))}
        </ul>
    );
}

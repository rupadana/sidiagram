import { Form, Head, Link } from '@inertiajs/react';
import { Plus } from 'lucide-react';
import { useState } from 'react';

import type { View } from '../../components/ListView';
import { Preview, ViewToggle, useListView } from '../../components/ListView';
import { Button, Field, Input, Modal } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { ago } from '../../lib/time';
import type { DiagramKind, DiagramSummary, Role } from '../../types';

interface Props {
    workspace: { id: number; name: string; role: Role | null; diagrams: DiagramSummary[] } | null;
}

export default function Index({ workspace }: Props) {
    const [creating, setCreating] = useState(false);
    const canCreate = workspace?.role && workspace.role !== 'viewer';
    const [view, choose] = useListView('diagrams.view');
    const hasDiagrams = (workspace?.diagrams.length ?? 0) > 0;

    return (
        <AppLayout>
            <Head title="Diagrams" />
            <div className="mx-auto flex max-w-6xl flex-col gap-10 px-4 py-6 md:px-8 md:py-8">
                {workspace && (
                    <section className="flex flex-col gap-4">
                        <header className="flex flex-wrap items-center justify-between gap-3">
                            <div>
                                <h1 className="text-xl font-semibold tracking-tight">Diagrams</h1>
                                <p className="text-sm text-zinc-600 dark:text-zinc-400">In {workspace.name}</p>
                            </div>
                            <div className="flex items-center gap-2">
                                {hasDiagrams && <ViewToggle view={view} onChange={choose} />}
                                {canCreate && (
                                    <Button onClick={() => setCreating(true)}>
                                        <Plus className="size-4" /> New diagram
                                    </Button>
                                )}
                            </div>
                        </header>
                        {workspace.role ? (
                            <DiagramList
                                view={view}
                                diagrams={workspace.diagrams}
                                onCreate={canCreate ? () => setCreating(true) : undefined}
                            />
                        ) : (
                            <p className="rounded-xl border border-dashed border-zinc-400 p-6 text-sm text-zinc-600 dark:border-zinc-600 dark:text-zinc-400">
                                You don't have access to diagrams in this workspace. Ask an owner or admin to give you
                                access.
                            </p>
                        )}
                    </section>
                )}

                {!workspace && (
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">
                        You are not in any workspace yet. Create one from the workspace menu.
                    </p>
                )}
            </div>

            <Modal open={creating} onClose={() => setCreating(false)} title={`New diagram in ${workspace?.name ?? ''}`}>
                {workspace && (
                    <Form action={`/workspaces/${workspace.id}/diagrams`} method="post" className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name}>
                                    <Input name="name" placeholder="e.g. Billing schema" required autoFocus />
                                </Field>
                                <fieldset className="flex flex-col gap-2">
                                    <legend className="mb-1 text-sm font-medium">Type</legend>
                                    {kinds.map((kind) => (
                                        <label
                                            key={kind.value}
                                            className="flex cursor-pointer items-start gap-3 rounded-lg p-3 ring-1 ring-zinc-200 has-checked:ring-2 has-checked:ring-teal-600 dark:ring-zinc-800"
                                        >
                                            <input
                                                type="radio"
                                                name="kind"
                                                value={kind.value}
                                                defaultChecked={kind.value === 'dbml'}
                                                className="mt-0.5 accent-teal-700"
                                            />
                                            <span className="flex flex-col">
                                                <span className="text-sm font-medium">{kind.label}</span>
                                                <span className="text-xs text-zinc-600 dark:text-zinc-400">
                                                    {kind.description}
                                                </span>
                                            </span>
                                        </label>
                                    ))}
                                </fieldset>
                                <Button disabled={processing}>Create diagram</Button>
                            </>
                        )}
                    </Form>
                )}
            </Modal>
        </AppLayout>
    );
}

const kinds: { value: DiagramKind; label: string; description: string }[] = [
    {
        value: 'dbml',
        label: 'Default',
        description: 'A database diagram: tables in DBML on a canvas you can arrange, with frames and notes.',
    },
    {
        value: 'mermaid',
        label: 'Mermaid',
        description: 'Any Mermaid diagram: flowcharts, sequence, class, state, ER and more, drawn from its source.',
    },
];

function DiagramList({ view, diagrams, onCreate }: { view: View; diagrams: DiagramSummary[]; onCreate?: () => void }) {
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

    if (view === 'grid') {
        return (
            <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                {diagrams.map((diagram) => (
                    <li key={diagram.id}>
                        <Link
                            href={`/diagrams/${diagram.id}`}
                            className="flex h-full flex-col overflow-hidden rounded-xl bg-white ring-1 ring-zinc-200 hover:ring-zinc-400 dark:bg-zinc-900 dark:ring-zinc-800 dark:hover:ring-zinc-600"
                        >
                            <div className="border-b border-zinc-200 dark:border-zinc-800">
                                <Preview
                                    src={`/diagrams/${diagram.id}/preview?v=${encodeURIComponent(diagram.updated_at)}`}
                                />
                            </div>
                            <span className="flex flex-col px-4 py-3">
                                <span className="truncate text-sm font-medium">{diagram.name}</span>
                                <span
                                    className="text-xs text-zinc-600 dark:text-zinc-400"
                                    title={new Date(diagram.updated_at).toLocaleString()}
                                >
                                    {diagram.kind === 'mermaid' && 'Mermaid · '}Updated {ago(diagram.updated_at)}
                                </span>
                            </span>
                        </Link>
                    </li>
                ))}
            </ul>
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
                        <span
                            className="text-xs text-zinc-600 dark:text-zinc-400"
                            title={new Date(diagram.updated_at).toLocaleString()}
                        >
                            {diagram.kind === 'mermaid' && 'Mermaid · '}Updated {ago(diagram.updated_at)}
                        </span>
                    </Link>
                </li>
            ))}
        </ul>
    );
}

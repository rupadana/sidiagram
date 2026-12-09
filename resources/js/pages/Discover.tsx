import { Head, Link, usePage } from '@inertiajs/react';
import { LayoutGrid, PenTool } from 'lucide-react';

import AppLayout from '../layouts/AppLayout';
import { ago } from '../lib/time';
import type { SharedProps } from '../types';

interface Recent {
    kind: 'diagram' | 'drawing';
    id: number;
    name: string;
    opened_at: string;
}

interface Shared {
    kind: 'diagram' | 'drawing';
    id: number;
    name: string;
    updated_at: string;
    workspace: string | null;
}

const kinds = {
    diagram: { label: 'Diagram', icon: LayoutGrid, href: (id: number) => `/diagrams/${id}` },
    drawing: { label: 'Drawing', icon: PenTool, href: (id: number) => `/drawings/${id}` },
};

export default function Discover({ recent, shared }: { recent: Recent[]; shared: Shared[] }) {
    const current = usePage<SharedProps>().props.switcher?.current;

    return (
        <AppLayout>
            <Head title="Discover" />
            <div className="mx-auto flex max-w-4xl flex-col gap-6 px-4 py-6 md:px-8 md:py-8">
                <header>
                    <h1 className="text-xl font-semibold tracking-tight">Recently opened</h1>
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">
                        {current
                            ? `Diagrams and drawings you opened in ${current.name}, newest first.`
                            : 'Create a workspace from the workspace menu to get started.'}
                    </p>
                </header>

                {current && recent.length === 0 && (
                    <div className="flex flex-col items-start gap-3 rounded-xl border border-dashed border-zinc-400 p-6 text-sm dark:border-zinc-600">
                        <p className="text-zinc-600 dark:text-zinc-400">
                            Nothing opened in this workspace yet. Open a diagram or drawing and it shows up here.
                        </p>
                        <div className="flex gap-4">
                            <Link href="/diagrams" className="font-medium text-teal-700 underline dark:text-teal-400">
                                Browse diagrams
                            </Link>
                            <Link href="/drawings" className="font-medium text-teal-700 underline dark:text-teal-400">
                                Browse drawings
                            </Link>
                        </div>
                    </div>
                )}

                {recent.length > 0 && (
                    <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                        {recent.map((item) => (
                            <DocumentCard
                                key={`${item.kind}-${item.id}`}
                                {...item}
                                meta={`Opened ${ago(item.opened_at)}`}
                            />
                        ))}
                    </ul>
                )}

                <section className="flex flex-col gap-3 pt-4">
                    <div>
                        <h2 className="text-lg font-semibold tracking-tight">Shared with me</h2>
                        <p className="text-sm text-zinc-600 dark:text-zinc-400">
                            Diagrams and drawings people invited your account to, from any workspace.
                        </p>
                    </div>
                    {shared.length === 0 ? (
                        <p className="rounded-xl border border-dashed border-zinc-400 p-6 text-sm text-zinc-600 dark:border-zinc-600 dark:text-zinc-400">
                            Nothing shared with you yet. When someone invites you to a diagram or drawing with Share, it
                            shows up here.
                        </p>
                    ) : (
                        <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                            {shared.map((item) => (
                                <DocumentCard
                                    key={`${item.kind}-${item.id}`}
                                    {...item}
                                    meta={`${item.workspace ? `${item.workspace} · ` : ''}Updated ${ago(item.updated_at)}`}
                                />
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </AppLayout>
    );
}

function DocumentCard({ kind, id, name, meta }: { kind: Recent['kind']; id: number; name: string; meta: string }) {
    const type = kinds[kind];
    return (
        <li>
            <Link
                href={type.href(id)}
                className="flex h-full flex-col gap-3 rounded-xl bg-white p-4 ring-1 ring-zinc-200 hover:ring-zinc-400 dark:bg-zinc-900 dark:ring-zinc-800 dark:hover:ring-zinc-600"
            >
                <span className="flex items-center gap-1.5 text-xs text-zinc-600 dark:text-zinc-400">
                    <type.icon aria-hidden="true" className="size-3.5" /> {type.label}
                </span>
                <span className="line-clamp-2 text-sm font-medium">{name}</span>
                <span className="mt-auto truncate text-xs text-zinc-600 dark:text-zinc-400">{meta}</span>
            </Link>
        </li>
    );
}

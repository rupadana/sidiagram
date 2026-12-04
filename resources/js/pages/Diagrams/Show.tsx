import { exporter, importer } from '@dbml/core';
import type { ExportFormat, ImportFormat } from '@dbml/core';
import { Form, Head, Link, router, usePage } from '@inertiajs/react';
import { useConnectionStatus } from '@laravel/echo-react';
import {
    Background,
    BackgroundVariant,
    Controls,
    MiniMap,
    Panel,
    ReactFlow,
    useEdgesState,
    useNodesState,
} from '@xyflow/react';
import type { Edge, Node, NodeTypes, ReactFlowInstance } from '@xyflow/react';
import { toPng } from 'html-to-image';
import {
    AlertTriangle,
    ArrowLeft,
    Cloud,
    CloudOff,
    Download,
    History,
    Eye,
    LayoutTemplate,
    Loader2,
    Share2,
    Trash2,
    Upload,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';

import DbmlEditor from '../../components/DbmlEditor';
import TableNode from '../../components/TableNode';
import { Avatar, Button, Field, IconButton, Input, Modal, Select } from '../../components/ui';
import { ThemeToggle, Toast, useTheme } from '../../layouts/AppLayout';
import { request, useCollab } from '../../lib/collab';
import type { ParseError, Position, TableData } from '../../lib/dbml';
import { arrange, parse } from '../../lib/dbml';
import type { Member, SharedProps } from '../../types';
import { roles } from '../../types';

interface Props {
    diagram: { id: number; name: string };
    state: string;
    workspace: { id: number; name: string };
    can: { update: boolean; share: boolean; delete: boolean };
    members: Member[];
}

const nodeTypes: NodeTypes = { table: TableNode };

export default function Show({ diagram, state, workspace, can, members }: Props) {
    const { auth, reverb } = usePage<SharedProps>().props;
    const user = auth.user!;
    const { doc, awareness, members: online, status } = useCollab(diagram.id, state, user, reverb);
    const connection = useConnectionStatus();
    const { dark } = useTheme();

    const text = useMemo(() => doc.getText('dbml'), [doc]);
    const positions = useMemo(() => doc.getMap<Position>('positions'), [doc]);

    const [nodes, setNodes, onNodesChange] = useNodesState<Node<TableData>>([]);
    const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);
    const [error, setError] = useState<ParseError | null>(null);
    const [split, setSplit] = useState(36);
    const [modal, setModal] = useState<'share' | 'import' | 'history' | null>(null);
    // Phones show one pane at a time; from md up both panes sit side by side.
    const [pane, setPane] = useState<'code' | 'diagram'>('diagram');
    const canvas = useRef<HTMLDivElement>(null);
    const [flow, setFlow] = useState<ReactFlowInstance<Node<TableData>>>();
    // A fresh object per click, so clicking the same table again still scrolls back to it.
    const [jump, setJump] = useState<{ line: number } | null>(null);

    const autoArrange = () => {
        const layout = arrange(nodes, edges);
        doc.transact(() => Object.entries(layout).forEach(([id, position]) => positions.set(id, position)));
        const duration = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 300;
        // Positions re-render on the next frame; fit after that so the view covers the new layout.
        requestAnimationFrame(() => requestAnimationFrame(() => void flow?.fitView({ duration })));
    };

    useEffect(() => {
        let frame = 0;

        const render = () => {
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(() => {
                const result = parse(text.toJSON(), positions.toJSON() as Record<string, Position>);

                if ('error' in result) {
                    setError(result.error);
                    return;
                }

                setError(null);
                setNodes((current) =>
                    result.nodes.map((node) => ({
                        ...node,
                        selected: current.find((n) => n.id === node.id)?.selected,
                    })),
                );
                setEdges(result.edges);
            });
        };

        render();
        text.observe(render);
        positions.observe(render);

        return () => {
            cancelAnimationFrame(frame);
            text.unobserve(render);
            positions.unobserve(render);
        };
    }, [text, positions, setNodes, setEdges]);

    const exportSql = (format: ExportFormat) => {
        try {
            download(`${diagram.name}.sql`, exporter.export(text.toJSON(), format), 'text/sql');
        } catch {
            alert('Fix the DBML errors before exporting.');
        }
    };

    const exportPng = async () => {
        const viewport = canvas.current?.querySelector<HTMLElement>('.react-flow__viewport');
        if (!viewport) return;
        const url = await toPng(canvas.current!, { backgroundColor: dark ? '#09090b' : '#ffffff' });
        const link = Object.assign(document.createElement('a'), { href: url, download: `${diagram.name}.png` });
        link.click();
    };

    const startResize = (event: React.PointerEvent) => {
        event.preventDefault();
        const move = (e: PointerEvent) => setSplit(Math.min(70, Math.max(20, (e.clientX / window.innerWidth) * 100)));
        const stop = () => {
            window.removeEventListener('pointermove', move);
            window.removeEventListener('pointerup', stop);
        };
        window.addEventListener('pointermove', move);
        window.addEventListener('pointerup', stop);
    };

    return (
        <div className="flex h-full flex-col">
            <Head title={diagram.name} />

            <header className="flex min-h-14 shrink-0 items-center gap-2 border-b border-zinc-200 px-2 md:gap-3 md:px-4 dark:border-zinc-800">
                <Link
                    href="/"
                    className="inline-flex size-11 shrink-0 items-center justify-center rounded-lg text-zinc-600 hover:bg-zinc-100 active:bg-zinc-200 md:size-9 dark:text-zinc-400 dark:hover:bg-zinc-800"
                    aria-label="Back to diagrams"
                >
                    <ArrowLeft aria-hidden="true" className="size-4" />
                </Link>
                <div className="flex min-w-0 flex-col leading-tight">
                    <span className="text-xs text-zinc-600 dark:text-zinc-400">{workspace.name}</span>
                    {can.update ? (
                        <input
                            defaultValue={diagram.name}
                            onBlur={(e) =>
                                e.target.value.trim() &&
                                e.target.value !== diagram.name &&
                                router.put(`/diagrams/${diagram.id}`, { name: e.target.value }, { preserveState: true })
                            }
                            aria-label="Diagram name"
                            className="w-36 truncate rounded bg-transparent sm:w-64 text-sm font-semibold focus:ring-2 focus:ring-teal-600 focus:outline-none"
                        />
                    ) : (
                        <span className="text-sm font-semibold">{diagram.name}</span>
                    )}
                </div>

                <SaveIndicator status={connection === 'connected' ? status : 'offline'} />
                {!can.update && (
                    <span className="hidden items-center gap-1 rounded-full bg-amber-100 sm:inline-flex px-2 py-0.5 text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-300">
                        <Eye className="size-3" /> View only
                    </span>
                )}

                <div className="ml-auto flex items-center gap-1 md:gap-2">
                    <div className="hidden -space-x-2 sm:flex">
                        {online.map((member) => (
                            <Avatar key={member.id} name={member.name} />
                        ))}
                    </div>

                    {can.update && (
                        <Button variant="ghost" onClick={() => setModal('import')}>
                            <Upload aria-hidden="true" className="size-4" />{' '}
                            <span className="sr-only lg:not-sr-only">Import</span>
                        </Button>
                    )}

                    <Button variant="ghost" onClick={() => setModal('history')}>
                        <History aria-hidden="true" className="size-4" />{' '}
                        <span className="sr-only lg:not-sr-only">History</span>
                    </Button>

                    <details
                        className="relative"
                        onKeyDown={(e) => e.key === 'Escape' && (e.currentTarget.open = false)}
                    >
                        <summary className="flex min-h-11 list-none items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-zinc-600 hover:bg-zinc-100 active:bg-zinc-200 md:min-h-9 dark:text-zinc-300 dark:hover:bg-zinc-800">
                            <Download aria-hidden="true" className="size-4" />{' '}
                            <span className="sr-only lg:not-sr-only">Export</span>
                        </summary>
                        {/* Close the menu once an export is picked. */}
                        <div
                            onClick={(e) => ((e.currentTarget.parentElement as HTMLDetailsElement).open = false)}
                            className="absolute right-0 z-20 mt-1 flex w-44 flex-col rounded-xl bg-white p-1 text-sm shadow-xl ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-800"
                        >
                            {(['mysql', 'postgres', 'mssql', 'oracle'] as ExportFormat[]).map((format) => (
                                <button
                                    key={format}
                                    onClick={() => exportSql(format)}
                                    className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                                >
                                    {format} SQL
                                </button>
                            ))}
                            <button
                                onClick={() => download(`${diagram.name}.dbml`, text.toJSON(), 'text/plain')}
                                className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                            >
                                DBML
                            </button>
                            <button
                                onClick={() => void exportPng()}
                                className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                            >
                                PNG image
                            </button>
                        </div>
                    </details>

                    {can.share && (
                        <Button onClick={() => setModal('share')}>
                            <Share2 aria-hidden="true" className="size-4" />{' '}
                            <span className="sr-only sm:not-sr-only">Share</span>
                        </Button>
                    )}
                    {can.delete && (
                        <IconButton
                            onClick={() =>
                                confirm(`Delete ${diagram.name}? This cannot be undone.`) &&
                                router.delete(`/diagrams/${diagram.id}`)
                            }
                            label="Delete diagram"
                            className="hover:text-red-700 dark:hover:text-red-400"
                        >
                            <Trash2 className="size-4" />
                        </IconButton>
                    )}
                    <ThemeToggle />
                </div>
            </header>

            <div
                role="group"
                aria-label="Pane"
                className="flex border-b border-zinc-200 p-1 md:hidden dark:border-zinc-800"
            >
                {(['code', 'diagram'] as const).map((name) => (
                    <button
                        key={name}
                        type="button"
                        aria-pressed={pane === name}
                        onClick={() => setPane(name)}
                        className="min-h-11 flex-1 rounded-lg text-sm font-medium text-zinc-600 capitalize aria-pressed:bg-zinc-100 aria-pressed:text-zinc-900 dark:text-zinc-400 dark:aria-pressed:bg-zinc-800 dark:aria-pressed:text-white"
                    >
                        {name}
                    </button>
                ))}
            </div>

            <div className="flex min-h-0 flex-1">
                <section
                    style={{ '--split': `${split}%` } as React.CSSProperties}
                    className={`${pane === 'code' ? 'flex' : 'hidden'} w-full min-w-0 flex-col bg-zinc-50 md:flex md:w-[var(--split)] dark:bg-zinc-900`}
                >
                    <div className="min-h-0 flex-1">
                        <DbmlEditor text={text} awareness={awareness} readOnly={!can.update} jump={jump} />
                    </div>
                    {error && (
                        <div className="flex items-start gap-2 border-t border-red-200 bg-red-50 px-4 py-2 text-xs text-red-700 dark:border-red-900 dark:bg-red-950/50 dark:text-red-300">
                            <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
                            <span>
                                {error.line && <strong>Line {error.line}: </strong>}
                                {error.message}
                            </span>
                        </div>
                    )}
                </section>

                <div
                    role="separator"
                    aria-orientation="vertical"
                    aria-label="Resize editor"
                    aria-valuenow={Math.round(split)}
                    aria-valuemin={20}
                    aria-valuemax={70}
                    tabIndex={0}
                    onPointerDown={startResize}
                    onKeyDown={(e) => {
                        const step = { ArrowLeft: -5, ArrowRight: 5 }[e.key];
                        if (step) setSplit((value) => Math.min(70, Math.max(20, value + step)));
                    }}
                    className="hidden w-1.5 shrink-0 cursor-col-resize bg-zinc-200 transition hover:bg-teal-600 md:block dark:bg-zinc-800"
                />

                <section
                    ref={canvas}
                    className={`${pane === 'diagram' ? 'block' : 'hidden'} relative min-w-0 flex-1 md:block`}
                >
                    <ReactFlow
                        nodes={nodes}
                        edges={edges}
                        nodeTypes={nodeTypes}
                        onNodesChange={onNodesChange}
                        onEdgesChange={onEdgesChange}
                        onNodeClick={(_, node) => node.data.line && setJump({ line: node.data.line })}
                        onNodeDragStop={(_, node) =>
                            can.update &&
                            positions.set(node.id, { x: Math.round(node.position.x), y: Math.round(node.position.y) })
                        }
                        nodesDraggable={can.update}
                        nodesConnectable={false}
                        minZoom={0.1}
                        onInit={setFlow}
                        fitView
                    >
                        <Background variant={BackgroundVariant.Dots} gap={18} size={1} />
                        <Controls showInteractive={false} />
                        {can.update && (
                            <Panel position="bottom-center">
                                <div className="flex items-center gap-1 rounded-xl bg-white p-1 shadow-md ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-700">
                                    <Button
                                        variant="ghost"
                                        onClick={autoArrange}
                                        disabled={nodes.length < 2 || error !== null}
                                        title="Lay out tables along their relationships"
                                    >
                                        <LayoutTemplate aria-hidden="true" className="size-4" /> Auto arrange
                                    </Button>
                                </div>
                            </Panel>
                        )}
                        <MiniMap pannable zoomable className="!hidden !rounded-xl !shadow-lg md:!block" />
                    </ReactFlow>
                </section>
            </div>

            <Modal open={modal === 'share'} onClose={() => setModal(null)} title="Share diagram">
                <ShareForm diagramId={diagram.id} members={members} />
            </Modal>
            <Modal open={modal === 'import'} onClose={() => setModal(null)} title="Import SQL">
                <ImportForm
                    onImport={(dbml) => {
                        doc.transact(() => {
                            text.delete(0, text.length);
                            text.insert(0, dbml);
                        });
                        setModal(null);
                    }}
                />
            </Modal>
            <Modal open={modal === 'history'} onClose={() => setModal(null)} title="Version history" wide>
                {modal === 'history' && (
                    <VersionHistory diagramId={diagram.id} canRestore={can.update} onRestored={() => setModal(null)} />
                )}
            </Modal>
            <Toast />
        </div>
    );
}

function SaveIndicator({ status }: { status: 'saved' | 'saving' | 'offline' }) {
    const map = {
        saved: { icon: Cloud, label: 'Saved', className: 'text-emerald-700 dark:text-emerald-400' },
        saving: { icon: Loader2, label: 'Saving…', className: 'text-zinc-600 dark:text-zinc-400 [&>svg]:animate-spin' },
        offline: { icon: CloudOff, label: 'Offline', className: 'text-amber-700 dark:text-amber-400' },
    }[status];

    return (
        <span role="status" className={`inline-flex shrink-0 items-center gap-1 text-xs ${map.className}`}>
            <map.icon aria-hidden="true" className="size-3.5" />{' '}
            <span className="sr-only sm:not-sr-only">{map.label}</span>
        </span>
    );
}

interface Version {
    id: number;
    reason: 'autosave' | 'ai_edit' | 'restore';
    user: string | null;
    created_at: string;
}

const versionLabels: Record<Version['reason'], string> = {
    autosave: 'Saved while editing',
    ai_edit: 'Before an AI edit',
    restore: 'Before a restore',
};

function VersionHistory({
    diagramId,
    canRestore,
    onRestored,
}: {
    diagramId: number;
    canRestore: boolean;
    onRestored: () => void;
}) {
    const base = `/diagrams/${diagramId}/versions`;
    const [versions, setVersions] = useState<Version[] | null>(null);
    const [selected, setSelected] = useState<number | null>(null);
    const [dbml, setDbml] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [restoring, setRestoring] = useState(false);

    useEffect(() => {
        request<{ versions: Version[] }>('GET', base)
            .then(({ versions }) => {
                setVersions(versions);
                setSelected(versions[0]?.id ?? null);
            })
            .catch(() => setError('Could not load the version history. Close this dialog and try again.'));
    }, [base]);

    useEffect(() => {
        if (selected === null) return;
        setDbml(null);
        request<{ dbml: string }>('GET', `${base}/${selected}`)
            .then(({ dbml }) => setDbml(dbml))
            .catch(() => setError('Could not load this version. Pick it again to retry.'));
    }, [base, selected]);

    const restore = async () => {
        if (selected === null) return;
        setRestoring(true);
        try {
            await request('POST', `${base}/${selected}/restore`);
            onRestored();
        } catch {
            setError('The restore failed. The diagram was not changed.');
            setRestoring(false);
        }
    };

    if (error)
        return (
            <p role="alert" className="text-sm text-red-700 dark:text-red-400">
                {error}
            </p>
        );

    if (versions === null) {
        return (
            <p className="flex items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                <Loader2 aria-hidden="true" className="size-4 animate-spin" /> Loading versions…
            </p>
        );
    }

    if (versions.length === 0) {
        return (
            <p className="text-sm text-zinc-600 dark:text-zinc-400">
                No earlier versions yet. A version is saved when someone edits after a few minutes without changes, and
                before every AI edit or restore.
            </p>
        );
    }

    return (
        <div className="grid gap-4 md:grid-cols-[16rem_1fr]">
            <ul className="max-h-[60vh] space-y-1 overflow-y-auto">
                {versions.map((version) => (
                    <li key={version.id}>
                        <button
                            type="button"
                            aria-current={version.id === selected}
                            onClick={() => setSelected(version.id)}
                            className="w-full rounded-lg px-3 py-2 text-left text-sm hover:bg-zinc-100 aria-[current=true]:bg-teal-50 aria-[current=true]:ring-1 aria-[current=true]:ring-teal-700 dark:hover:bg-zinc-800 dark:aria-[current=true]:bg-teal-950 dark:aria-[current=true]:ring-teal-400"
                        >
                            <span className="block font-medium">{new Date(version.created_at).toLocaleString()}</span>
                            <span className="block text-zinc-600 dark:text-zinc-400">
                                {versionLabels[version.reason]}
                                {version.user && ` · ${version.user}`}
                            </span>
                        </button>
                    </li>
                ))}
            </ul>

            <div className="flex min-w-0 flex-col gap-3">
                <pre className="max-h-[52vh] min-h-48 overflow-auto rounded-lg bg-zinc-50 p-3 font-mono text-xs leading-relaxed text-zinc-800 ring-1 ring-zinc-200 dark:bg-zinc-950 dark:text-zinc-200 dark:ring-zinc-800">
                    {dbml ?? 'Loading…'}
                </pre>
                {canRestore && (
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <p className="text-xs text-zinc-600 dark:text-zinc-400">
                            Restoring keeps the current content as a version, so you can undo it here.
                        </p>
                        <Button onClick={restore} disabled={dbml === null || restoring}>
                            {restoring ? 'Restoring…' : 'Restore this version'}
                        </Button>
                    </div>
                )}
            </div>
        </div>
    );
}

function ShareForm({ diagramId, members }: { diagramId: number; members: Member[] }) {
    const shareable = roles.filter((role) => role !== 'owner');

    return (
        <div className="flex flex-col gap-5">
            <Form
                action={`/diagrams/${diagramId}/members`}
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
                Workspace members already have access through their workspace role.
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
                                            `/diagrams/${diagramId}/members/${member.id}`,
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
                                        router.delete(`/diagrams/${diagramId}/members/${member.id}`, {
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

function ImportForm({ onImport }: { onImport: (dbml: string) => void }) {
    const [sql, setSql] = useState('');
    const [format, setFormat] = useState<ImportFormat>('mysql');
    const [error, setError] = useState<string | null>(null);

    return (
        <div className="flex flex-col gap-4">
            <Field label="Dialect">
                <Select value={format} onChange={(e) => setFormat(e.target.value as ImportFormat)} className="w-full">
                    <option value="mysql">MySQL</option>
                    <option value="postgres">PostgreSQL</option>
                    <option value="mssql">SQL Server</option>
                    <option value="snowflake">Snowflake</option>
                    <option value="schemarb">Rails schema.rb</option>
                </Select>
            </Field>
            <Field label="SQL" error={error ?? undefined}>
                <textarea
                    value={sql}
                    onChange={(e) => setSql(e.target.value)}
                    rows={10}
                    placeholder="CREATE TABLE users (...);"
                    className="w-full rounded-lg bg-white p-3 font-mono text-xs ring-1 ring-zinc-500 focus:ring-2 focus:ring-teal-600 focus:outline-none dark:bg-zinc-950"
                />
            </Field>
            <p className="text-xs text-zinc-600 dark:text-zinc-400">
                This replaces the current DBML. You can undo with ⌘Z in the editor.
            </p>
            <Button
                onClick={() => {
                    try {
                        onImport(importer.import(sql, format));
                        setError(null);
                    } catch (e) {
                        setError(e instanceof Error ? e.message : 'Could not parse the SQL.');
                    }
                }}
            >
                Replace with imported schema
            </Button>
        </div>
    );
}

function download(name: string, content: string, type: string) {
    const url = URL.createObjectURL(new Blob([content], { type }));
    Object.assign(document.createElement('a'), { href: url, download: name }).click();
    URL.revokeObjectURL(url);
}

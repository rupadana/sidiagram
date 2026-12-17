import { exporter, importer } from '@dbml/core';
import type { ExportFormat, ImportFormat } from '@dbml/core';
import { Head, Link, router, usePage } from '@inertiajs/react';
import { useConnectionStatus } from '@laravel/echo-react';
import {
    Background,
    BackgroundVariant,
    Controls,
    MiniMap,
    Panel,
    ReactFlow,
    useEdgesState,
    getViewportForBounds,
    useNodesState,
} from '@xyflow/react';
import type { Edge, Node, NodeTypes, ReactFlowInstance, XYPosition } from '@xyflow/react';
import { toPng } from 'html-to-image';
import {
    AlertTriangle,
    ArrowLeft,
    Cloud,
    CloudOff,
    Download,
    Frame,
    History,
    Eye,
    LayoutTemplate,
    Loader2,
    Share2,
    StickyNote,
    Trash2,
    Upload,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';

import { CanvasContext, FrameNode, NoteNode } from '../../components/CanvasNodes';
import DbmlEditor from '../../components/DbmlEditor';
import MermaidView, { mermaidPng } from '../../components/MermaidView';
import ShareForm from '../../components/ShareForm';
import { CursorChat, Cursors } from '../../components/Presence';
import TableNode from '../../components/TableNode';
import { Avatar, Button, Field, IconButton, Modal, Select } from '../../components/ui';
import { ThemeToggle, Toast, useTheme } from '../../layouts/AppLayout';
import type { CanvasItem } from '../../lib/canvas';
import { canvasNodes, insideFrame, sizes } from '../../lib/canvas';
import { REMOTE, request, useCollab } from '../../lib/collab';
import type { ParseError, Position, TableData } from '../../lib/dbml';
import { arrange, parse } from '../../lib/dbml';
import type { DiffLine } from '../../lib/diff';
import { diffLines, hunks } from '../../lib/diff';
import type { DiagramKind, Member, SharedProps } from '../../types';

interface Props {
    diagram: { id: number; name: string; kind: DiagramKind };
    state: string;
    workspace: { id: number; name: string };
    can: { update: boolean; share: boolean; delete: boolean };
    members: Member[];
}

const nodeTypes: NodeTypes = { table: TableNode, note: NoteNode, frame: FrameNode };

const keepSelection = (current: Node[], next: Node[]) =>
    next.map((node) => ({ ...node, selected: current.find((n) => n.id === node.id)?.selected }));

export default function Show({ diagram, state, workspace, can, members }: Props) {
    const { auth, reverb } = usePage<SharedProps>().props;
    const user = auth.user!;
    const { doc, awareness, members: online, status } = useCollab(diagram.id, state, user, reverb);
    const connection = useConnectionStatus();
    const { dark } = useTheme();
    const isMermaid = diagram.kind === 'mermaid';
    const mermaidHost = useRef<HTMLDivElement>(null);
    const background = dark ? '#09090b' : '#ffffff';

    const text = useMemo(() => doc.getText('dbml'), [doc]);
    const positions = useMemo(() => doc.getMap<Position>('positions'), [doc]);
    const canvasItems = useMemo(() => doc.getMap<CanvasItem>('canvas'), [doc]);

    const [nodes, setNodes, onNodesChange] = useNodesState<Node>([]);
    const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);
    const [error, setError] = useState<ParseError | null>(null);
    const [split, setSplit] = useState(36);
    const [modal, setModal] = useState<'share' | 'import' | 'history' | null>(null);
    // Phones show one pane at a time; from md up both panes sit side by side.
    const [pane, setPane] = useState<'code' | 'diagram'>('diagram');
    const canvas = useRef<HTMLDivElement>(null);
    const [flow, setFlow] = useState<ReactFlowInstance<Node>>();
    const [editing, setEditing] = useState<string | null>(null);
    const setActivity = (activity: string | null) => awareness.setLocalStateField('activity', activity);
    useEffect(() => setActivity(editing ? 'Writing a note' : null), [editing]); // eslint-disable-line react-hooks/exhaustive-deps
    // While a frame is dragged, where each node inside it started, so they move along with it.
    const frameDrag = useRef<{ start: XYPosition; origins: Map<string, XYPosition> } | null>(null);
    // The list's thumbnail: the whole diagram, sent a few seconds after this editor's own last change.
    useEffect(() => {
        if (!can.update || (!flow && !isMermaid)) return;
        let timer: ReturnType<typeof setTimeout> | undefined;
        const send = async () => {
            if (isMermaid) {
                const url = mermaidHost.current && (await mermaidPng(mermaidHost.current, background, [640, 400]));
                if (url)
                    await request('PUT', `/diagrams/${diagram.id}/preview`, { preview: url.split(',')[1] }).catch(
                        () => {},
                    );
                return;
            }
            if (!flow) return;
            const viewport = canvas.current?.querySelector<HTMLElement>('.react-flow__viewport');
            const all = flow.getNodes();
            if (!viewport || all.length === 0) return;
            const [width, height] = [640, 400];
            const view = getViewportForBounds(flow.getNodesBounds(all), width, height, 0.05, 1, 0.08);
            try {
                const url = await toPng(viewport, {
                    backgroundColor: dark ? '#09090b' : '#ffffff',
                    width,
                    height,
                    style: {
                        width: `${width}px`,
                        height: `${height}px`,
                        transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})`,
                    },
                });
                await request('PUT', `/diagrams/${diagram.id}/preview`, { preview: url.split(',')[1] });
            } catch {
                // A stale thumbnail is fine; the diagram itself is already saved.
            }
        };
        const changed = (_: Uint8Array, origin: unknown) => {
            if (origin === REMOTE) return;
            clearTimeout(timer);
            timer = setTimeout(() => void send(), 3000);
        };
        doc.on('update', changed);
        return () => {
            doc.off('update', changed);
            clearTimeout(timer);
        };
    }, [can.update, flow, doc, dark, diagram.id, isMermaid, background]);
    // A fresh object per click, so clicking the same table again still scrolls back to it.
    const [jump, setJump] = useState<{ line: number } | null>(null);

    const autoArrange = () => {
        const layout = arrange(
            nodes.filter((node) => node.type === 'table'),
            edges,
        );
        doc.transact(() => Object.entries(layout).forEach(([id, position]) => positions.set(id, position)));
        const duration = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 300;
        // Positions re-render on the next frame; fit after that so the view covers the new layout.
        requestAnimationFrame(() => requestAnimationFrame(() => void flow?.fitView({ duration })));
    };

    useEffect(() => {
        if (isMermaid) return;
        let frame = 0;

        const render = () => {
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(() => {
                const { frames, notes } = canvasNodes(canvasItems.toJSON() as Record<string, CanvasItem>);
                const result = parse(text.toJSON(), positions.toJSON() as Record<string, Position>);

                if ('error' in result) {
                    // Keep the last good tables on screen while the DBML is being fixed; notes still update.
                    setError(result.error);
                    setNodes((current) =>
                        keepSelection(current, [...frames, ...current.filter((n) => n.type === 'table'), ...notes]),
                    );
                    return;
                }

                setError(null);
                const tables = result.nodes.map((node) => ({ ...node, deletable: false }));
                setNodes((current) => keepSelection(current, [...frames, ...tables, ...notes]));
                setEdges(result.edges);
            });
        };

        render();
        text.observe(render);
        positions.observe(render);
        canvasItems.observe(render);

        return () => {
            cancelAnimationFrame(frame);
            text.unobserve(render);
            positions.unobserve(render);
            canvasItems.unobserve(render);
        };
    }, [text, positions, canvasItems, setNodes, setEdges, isMermaid]);

    const updateItem = (id: string, patch: Partial<CanvasItem>) => {
        const item = canvasItems.get(id);
        if (!item) return;
        const rounded = Object.fromEntries(
            Object.entries(patch).map(([key, value]) => [key, typeof value === 'number' ? Math.round(value) : value]),
        );
        canvasItems.set(id, { ...item, ...rounded });
    };

    const addItem = (kind: CanvasItem['kind']) => {
        const rect = canvas.current?.getBoundingClientRect();
        if (!flow || !rect) return;
        const center = flow.screenToFlowPosition({ x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });
        const { width, height } = sizes[kind];
        const id = crypto.randomUUID();

        canvasItems.set(id, {
            kind,
            x: Math.round(center.x - width / 2),
            y: Math.round(center.y - height / 2),
            width,
            height,
            text: '',
            color: 'yellow',
        });
        setEditing(id);
    };

    const savePositions = (moved: Node[]) =>
        doc.transact(() =>
            moved.forEach((node) => {
                const position = { x: Math.round(node.position.x), y: Math.round(node.position.y) };
                if (node.type === 'table') positions.set(node.id, position);
                else updateItem(node.id, position);
            }),
        );

    const exportSql = (format: ExportFormat) => {
        try {
            download(`${diagram.name}.sql`, exporter.export(text.toJSON(), format), 'text/sql');
        } catch {
            alert('Fix the DBML errors before exporting.');
        }
    };

    const exportPng = async () => {
        if (isMermaid) {
            const url = mermaidHost.current && (await mermaidPng(mermaidHost.current, background));
            if (url) Object.assign(document.createElement('a'), { href: url, download: `${diagram.name}.png` }).click();
            return;
        }
        const viewport = canvas.current?.querySelector<HTMLElement>('.react-flow__viewport');
        const all = flow?.getNodes() ?? [];
        if (!viewport || !flow || all.length === 0) return;
        // The whole diagram at 100%, whatever the screen's zoom and scroll.
        const bounds = flow.getNodesBounds(all);
        const pad = 40;
        const [width, height] = [bounds.width + pad * 2, bounds.height + pad * 2];
        const url = await toPng(viewport, {
            backgroundColor: dark ? '#09090b' : '#ffffff',
            width,
            height,
            pixelRatio: 2,
            style: {
                width: `${width}px`,
                height: `${height}px`,
                transform: `translate(${pad - bounds.x}px, ${pad - bounds.y}px) scale(1)`,
            },
        });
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
                    href="/diagrams"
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

                    {can.update && !isMermaid && (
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
                            {(isMermaid ? [] : (['mysql', 'postgres', 'mssql', 'oracle'] as ExportFormat[])).map(
                                (format) => (
                                    <button
                                        key={format}
                                        onClick={() => exportSql(format)}
                                        className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                                    >
                                        {format} SQL
                                    </button>
                                ),
                            )}
                            <button
                                onClick={() =>
                                    download(
                                        `${diagram.name}.${isMermaid ? 'mmd' : 'dbml'}`,
                                        text.toJSON(),
                                        'text/plain',
                                    )
                                }
                                className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                            >
                                {isMermaid ? 'Mermaid' : 'DBML'}
                            </button>
                            {isMermaid && (
                                <button
                                    onClick={() => {
                                        const svg = mermaidHost.current?.querySelector('svg');
                                        // outerHTML writes HTML (<br> unclosed); an .svg file must be XML.
                                        if (svg)
                                            download(
                                                `${diagram.name}.svg`,
                                                new XMLSerializer().serializeToString(svg),
                                                'image/svg+xml',
                                            );
                                    }}
                                    className="min-h-11 rounded-lg px-3 py-1.5 text-left hover:bg-zinc-100 active:bg-zinc-200 md:min-h-0 dark:hover:bg-zinc-800"
                                >
                                    SVG image
                                </button>
                            )}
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
                    <div
                        className="min-h-0 flex-1"
                        onFocus={() =>
                            can.update && setActivity(isMermaid ? 'Editing the Mermaid' : 'Editing the DBML')
                        }
                        onBlur={() => setActivity(null)}
                    >
                        <DbmlEditor
                            text={text}
                            awareness={awareness}
                            readOnly={!can.update}
                            jump={jump}
                            language={isMermaid ? 'mermaid' : 'dbml'}
                        />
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
                    {isMermaid ? (
                        <MermaidView source={text} dark={dark} host={mermaidHost} onError={setError} />
                    ) : (
                        <CanvasContext.Provider
                            value={{ editable: can.update, editing, setEditing, update: updateItem }}
                        >
                            <ReactFlow
                                nodes={nodes}
                                edges={edges}
                                nodeTypes={nodeTypes}
                                onNodesChange={onNodesChange}
                                onEdgesChange={onEdgesChange}
                                onNodeClick={(_, node) => {
                                    const { line } = node.data as Partial<TableData>;
                                    if (node.type === 'table' && line) setJump({ line });
                                }}
                                onNodeDragStart={(_, node) => {
                                    const { name, text: note } = node.data as { name?: string; text?: string };
                                    setActivity(`Moving ${name || note?.split('\n')[0].slice(0, 30) || node.type}`);
                                    if (node.type !== 'frame') return;
                                    const inside = insideFrame(node, nodes).filter((n) => !n.selected);
                                    frameDrag.current = {
                                        start: node.position,
                                        origins: new Map(inside.map((n) => [n.id, n.position])),
                                    };
                                }}
                                onNodeDrag={(_, node) => {
                                    const drag = frameDrag.current;
                                    if (!drag || node.type !== 'frame') return;
                                    const dx = node.position.x - drag.start.x;
                                    const dy = node.position.y - drag.start.y;
                                    setNodes((current) =>
                                        current.map((n) => {
                                            const origin = drag.origins.get(n.id);
                                            return origin
                                                ? { ...n, position: { x: origin.x + dx, y: origin.y + dy } }
                                                : n;
                                        }),
                                    );
                                }}
                                onNodeDragStop={(_, __, dragged) => {
                                    const contained = nodes.filter((n) => frameDrag.current?.origins.has(n.id));
                                    frameDrag.current = null;
                                    setActivity(null);
                                    if (can.update) savePositions([...dragged, ...contained]);
                                }}
                                onNodesDelete={(deleted) =>
                                    doc.transact(() => deleted.forEach((node) => canvasItems.delete(node.id)))
                                }
                                deleteKeyCode={can.update ? ['Backspace', 'Delete'] : null}
                                nodesDraggable={can.update}
                                nodesConnectable={false}
                                // A selected frame would otherwise jump above the tables inside it and swallow their clicks.
                                elevateNodesOnSelect={false}
                                minZoom={0.1}
                                onInit={setFlow}
                                fitView
                            >
                                <Background variant={BackgroundVariant.Dots} gap={18} size={1} />
                                <Controls showInteractive={false} />
                                <Cursors awareness={awareness} />
                                <CursorChat awareness={awareness} surface={canvas} />
                                {can.update && (
                                    <Panel position="bottom-center">
                                        <div className="flex items-center gap-1 rounded-xl bg-white p-1 shadow-md ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-700">
                                            <Button
                                                variant="ghost"
                                                onClick={() => addItem('note')}
                                                title="Add a sticky note"
                                            >
                                                <StickyNote aria-hidden="true" className="size-4" /> Note
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                onClick={() => addItem('frame')}
                                                title="Add a frame to group part of the flow"
                                            >
                                                <Frame aria-hidden="true" className="size-4" /> Frame
                                            </Button>
                                            <span
                                                aria-hidden="true"
                                                className="mx-1 h-6 w-px bg-zinc-200 dark:bg-zinc-700"
                                            />
                                            <Button
                                                variant="ghost"
                                                onClick={autoArrange}
                                                disabled={
                                                    nodes.filter((node) => node.type === 'table').length < 2 ||
                                                    error !== null
                                                }
                                                title="Lay out tables along their relationships"
                                            >
                                                <LayoutTemplate aria-hidden="true" className="size-4" /> Auto arrange
                                            </Button>
                                        </div>
                                    </Panel>
                                )}
                                <MiniMap pannable zoomable className="!hidden !rounded-xl !shadow-lg md:!block" />
                            </ReactFlow>
                        </CanvasContext.Provider>
                    )}
                </section>
            </div>

            <Modal open={modal === 'share'} onClose={() => setModal(null)} title="Share diagram">
                <ShareForm base={`/diagrams/${diagram.id}`} members={members} />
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
                    <VersionHistory
                        diagramId={diagram.id}
                        current={text.toJSON()}
                        canRestore={can.update}
                        onRestored={() => setModal(null)}
                    />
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

// A version holds the content from before a change, so each entry reads as that change: who made it, when, and the diff.
const changeLabels: Record<Version['reason'], string> = {
    autosave: 'Edited',
    ai_edit: 'Edited with AI',
    restore: 'Restored an older version',
};

function VersionHistory({
    diagramId,
    current,
    canRestore,
    onRestored,
}: {
    diagramId: number;
    current: string;
    canRestore: boolean;
    onRestored: () => void;
}) {
    const base = `/diagrams/${diagramId}/versions`;
    const [versions, setVersions] = useState<Version[] | null>(null);
    const [selected, setSelected] = useState(0);
    const [contents, setContents] = useState<Record<number, string>>({});
    const [error, setError] = useState<string | null>(null);
    const [restoring, setRestoring] = useState(false);

    useEffect(() => {
        request<{ versions: Version[] }>('GET', base)
            .then(({ versions }) => setVersions(versions))
            .catch(() => setError('Could not load the version history. Close this dialog and try again.'));
    }, [base]);

    // The change at `selected` turns its version into the next newer one, or into the current content.
    const before = versions?.[selected];
    const after = selected > 0 ? versions?.[selected - 1] : undefined;

    useEffect(() => {
        for (const version of [before, after]) {
            if (!version || version.id in contents) continue;
            request<{ dbml: string }>('GET', `${base}/${version.id}`)
                .then(({ dbml }) => setContents((loaded) => ({ ...loaded, [version.id]: dbml })))
                .catch(() => setError('Could not load this change. Close this dialog and try again.'));
        }
    }, [base, before, after, contents]);

    const beforeText = before ? contents[before.id] : undefined;
    const afterText = after ? contents[after.id] : current;
    const diff = useMemo(
        () => (beforeText === undefined || afterText === undefined ? null : diffLines(beforeText, afterText)),
        [beforeText, afterText],
    );

    const restore = async () => {
        if (!before) return;
        setRestoring(true);
        try {
            await request('POST', `${base}/${before.id}/restore`);
            onRestored();
        } catch {
            setError('The restore failed. The diagram was not changed.');
            setRestoring(false);
        }
    };

    if (error) {
        return (
            <p role="alert" className="text-sm text-red-700 dark:text-red-400">
                {error}
            </p>
        );
    }

    if (versions === null) {
        return (
            <p className="flex items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                <Loader2 aria-hidden="true" className="size-4 animate-spin" /> Loading history…
            </p>
        );
    }

    if (versions.length === 0) {
        return (
            <p className="text-sm text-zinc-600 dark:text-zinc-400">
                No changes recorded yet. A change is recorded when someone edits after a few minutes without changes,
                and on every AI edit or restore.
            </p>
        );
    }

    const added = diff?.filter((line) => line.kind === 'add').length ?? 0;
    const removed = diff?.filter((line) => line.kind === 'del').length ?? 0;

    return (
        <div className="grid gap-4 md:grid-cols-[16rem_1fr]">
            <ul className="max-h-[60vh] space-y-1 overflow-y-auto">
                {versions.map((version, index) => (
                    <li key={version.id}>
                        <button
                            type="button"
                            aria-current={index === selected}
                            onClick={() => setSelected(index)}
                            className="w-full rounded-lg px-3 py-2 text-left text-sm hover:bg-zinc-100 aria-[current=true]:bg-teal-50 aria-[current=true]:ring-1 aria-[current=true]:ring-teal-700 dark:hover:bg-zinc-800 dark:aria-[current=true]:bg-teal-950 dark:aria-[current=true]:ring-teal-400"
                        >
                            <span className="block font-medium">
                                {changeLabels[version.reason]}
                                {version.user && ` by ${version.user}`}
                            </span>
                            <span className="block text-zinc-600 dark:text-zinc-400">
                                {new Date(version.created_at).toLocaleString()}
                            </span>
                        </button>
                    </li>
                ))}
            </ul>

            <div className="flex min-w-0 flex-col gap-3">
                {diff === null ? (
                    <p className="flex min-h-48 items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                        <Loader2 aria-hidden="true" className="size-4 animate-spin" /> Loading changes…
                    </p>
                ) : (
                    <>
                        <p className="text-xs text-zinc-600 dark:text-zinc-400">
                            <span className="font-medium text-emerald-800 dark:text-emerald-300">+{added}</span>{' '}
                            <span className="font-medium text-red-800 dark:text-red-300">−{removed}</span> lines
                            {selected === 0 ? ', up to the current diagram' : ''}
                        </p>
                        <DiffView lines={diff} />
                    </>
                )}
                {canRestore && (
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <p className="text-xs text-zinc-600 dark:text-zinc-400">
                            Restoring keeps the current content in the history, so you can undo it here.
                        </p>
                        <Button onClick={restore} disabled={beforeText === undefined || restoring}>
                            {restoring ? 'Restoring…' : 'Restore to before this change'}
                        </Button>
                    </div>
                )}
            </div>
        </div>
    );
}

function DiffView({ lines }: { lines: DiffLine[] }) {
    const groups = hunks(lines);

    if (groups.length === 0) {
        return (
            <p className="min-h-48 rounded-lg p-3 text-sm text-zinc-600 ring-1 ring-zinc-200 dark:text-zinc-400 dark:ring-zinc-800">
                The DBML did not change; only table positions moved.
            </p>
        );
    }

    const style = {
        add: 'bg-emerald-50 text-emerald-900 dark:bg-emerald-950 dark:text-emerald-200',
        del: 'bg-red-50 text-red-900 dark:bg-red-950 dark:text-red-200',
        same: 'text-zinc-600 dark:text-zinc-400',
    };
    const sign = { add: '+', del: '−', same: ' ' };

    return (
        <div className="max-h-[52vh] min-h-48 overflow-auto rounded-lg py-1 font-mono text-xs leading-relaxed ring-1 ring-zinc-200 dark:ring-zinc-800">
            {groups.map((group, index) => (
                <div key={index}>
                    {index > 0 && (
                        <div aria-hidden="true" className="px-3 text-zinc-500 select-none">
                            ⋯
                        </div>
                    )}
                    {group.map((line, i) => (
                        <div key={i} className={`flex whitespace-pre ${style[line.kind]}`}>
                            <span className="w-10 shrink-0 pr-2 text-right opacity-70 select-none">{line.line}</span>
                            <span
                                aria-label={
                                    line.kind === 'same' ? undefined : line.kind === 'add' ? 'added' : 'removed'
                                }
                                className="w-4 shrink-0 select-none"
                            >
                                {sign[line.kind]}
                            </span>
                            <span className="pr-3">{line.text || ' '}</span>
                        </div>
                    ))}
                </div>
            ))}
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

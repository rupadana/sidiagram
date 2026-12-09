import type { ExcalidrawImperativeAPI, ExcalidrawProps } from '@excalidraw/excalidraw/types';
import { Head, Link, router, usePage } from '@inertiajs/react';
import { ArrowLeft, Cloud, CloudOff, Eye, History, Loader2, Moon, Share2, Sun, Trash2 } from 'lucide-react';
import { Suspense, lazy, useCallback, useEffect, useRef, useState } from 'react';

import ShareForm from '../../components/ShareForm';
import { Avatar, Button, IconButton, Modal } from '../../components/ui';
import { Toast, useTheme } from '../../layouts/AppLayout';
import { useDrawingSync } from '../../lib/drawing-sync';
import type { DrawingSummary, Member, SharedProps } from '../../types';

// Excalidraw is large and touches `window` on import, so it loads in its own chunk on the client.
const Editor = lazy(async () => {
    const [{ Excalidraw, MainMenu, exportToBlob, exportToSvg, serializeAsJSON }] = await Promise.all([
        import('@excalidraw/excalidraw'),
        import('@excalidraw/excalidraw/index.css'),
    ]);
    serialize = serializeAsJSON;
    toSvg = exportToSvg;
    toBlob = exportToBlob;

    // The default menu minus Excalidraw's social links and its own theme switch (the app header has one).
    return {
        default: (props: ExcalidrawProps) => (
            <Excalidraw {...props}>
                <MainMenu>
                    <MainMenu.DefaultItems.LoadScene />
                    <MainMenu.DefaultItems.SaveToActiveFile />
                    <MainMenu.DefaultItems.Export />
                    <MainMenu.DefaultItems.SaveAsImage />
                    <MainMenu.DefaultItems.SearchMenu />
                    <MainMenu.DefaultItems.Help />
                    <MainMenu.DefaultItems.ClearCanvas />
                    <MainMenu.Separator />
                    <MainMenu.DefaultItems.ChangeCanvasBackground />
                </MainMenu>
            </Excalidraw>
        ),
    };
});
let serialize: typeof import('@excalidraw/excalidraw').serializeAsJSON;
let toSvg: typeof import('@excalidraw/excalidraw').exportToSvg;
let toBlob: typeof import('@excalidraw/excalidraw').exportToBlob;

type Status = 'saved' | 'unsaved' | 'saving' | 'error';

interface Props {
    drawing: DrawingSummary;
    scene: string;
    workspace: { id: number; name: string };
    can: { update: boolean; share: boolean; delete: boolean };
    members: Member[];
}

const SAVE_DELAY = 1000;

export default function Show({ drawing, scene, workspace, can, members: shares }: Props) {
    const { auth, reverb } = usePage<SharedProps>().props;
    const { dark, toggle } = useTheme();
    const [status, setStatus] = useState<Status>('saved');
    const api = useRef<ExcalidrawImperativeAPI | null>(null);
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
    const dirty = useRef(false);
    const [history, setHistory] = useState(false);
    const [sharing, setSharing] = useState(false);

    // Only the first render's scene: later prop updates (after a rename) must not reset the editor.
    const [initialData] = useState(() => ({ ...parseScene(scene), scrollToContent: true }));

    // onChange also fires for scrolling and selection; only a changed element version means new content.
    const version = useRef(sceneVersion(initialData.elements ?? []));

    const fetchScene = useCallback(
        async () => parseScene((await request<{ scene: string }>('GET', `/drawings/${drawing.id}/scene`)).scene),
        [drawing.id],
    );
    // Collaborators' changes are already saved by them, so they don't make this editor dirty.
    const onRemote = useCallback((elements: Versioned) => {
        version.current = sceneVersion(elements);
    }, []);
    const { members, share, saved, pointer, apply } = useDrawingSync({
        drawingId: drawing.id,
        user: auth.user!,
        reverb,
        api,
        fetchScene,
        onRemote,
    });

    const save = useCallback(async () => {
        clearTimeout(timer.current);
        if (!dirty.current || !api.current || !serialize) return;

        dirty.current = false;
        setStatus('saving');
        try {
            const editor = api.current;
            const data = JSON.parse(
                serialize(editor.getSceneElements(), editor.getAppState(), editor.getFiles(), 'local'),
            );
            // Deleted elements are kept so the server's merge doesn't bring back what a collaborator removed.
            const scene = JSON.stringify({ ...data, elements: editor.getSceneElementsIncludingDeleted() });
            const preview = await thumbnail(editor);
            await request('PUT', `/drawings/${drawing.id}/scene`, { scene, preview });
            setStatus(dirty.current ? 'unsaved' : 'saved');
            saved();
        } catch {
            dirty.current = true;
            setStatus('error');
        }
    }, [drawing.id, saved]);

    const onChange = useCallback(
        (elements: Versioned) => {
            const next = sceneVersion(elements);
            if (!can.update || next === version.current) return;

            version.current = next;
            dirty.current = true;
            setStatus('unsaved');
            share();
            clearTimeout(timer.current);
            timer.current = setTimeout(() => void save(), SAVE_DELAY);
        },
        [can.update, save, share],
    );

    useEffect(() => {
        const warn = (e: BeforeUnloadEvent) => {
            if (dirty.current) e.preventDefault();
        };
        window.addEventListener('beforeunload', warn);
        return () => window.removeEventListener('beforeunload', warn);
    }, []);

    // Leaving the page within the debounce window still saves the last strokes.
    useEffect(() => () => void save(), [save]);

    const restore = async (versionId: number) => {
        // Save pending strokes first, so the restore keeps them in the history.
        await save();
        const { scene } = await request<{ scene: string }>(
            'POST',
            `/drawings/${drawing.id}/versions/${versionId}/restore`,
        );
        // The restored elements carry higher versions, so they win the merge here and in collaborators' editors.
        const { elements = [], files } = parseScene(scene);
        apply(elements, files);
        saved(true);
        setHistory(false);
    };

    return (
        <div className="flex h-full flex-col">
            <Head title={drawing.name} />

            <header className="flex min-h-14 shrink-0 items-center gap-2 border-b border-zinc-200 px-2 md:gap-3 md:px-4 dark:border-zinc-800">
                <Link
                    href="/drawings"
                    className="inline-flex size-11 shrink-0 items-center justify-center rounded-lg text-zinc-600 hover:bg-zinc-100 active:bg-zinc-200 md:size-9 dark:text-zinc-400 dark:hover:bg-zinc-800"
                    aria-label="Back to drawings"
                >
                    <ArrowLeft aria-hidden="true" className="size-4" />
                </Link>
                <div className="flex min-w-0 flex-col leading-tight">
                    <span className="text-xs text-zinc-600 dark:text-zinc-400">{workspace.name}</span>
                    {can.update ? (
                        <input
                            defaultValue={drawing.name}
                            onBlur={(e) =>
                                e.target.value.trim() &&
                                e.target.value !== drawing.name &&
                                router.put(`/drawings/${drawing.id}`, { name: e.target.value }, { preserveState: true })
                            }
                            aria-label="Drawing name"
                            className="w-36 truncate rounded bg-transparent text-sm font-semibold focus:ring-2 focus:ring-teal-600 focus:outline-none sm:w-64"
                        />
                    ) : (
                        <span className="text-sm font-semibold">{drawing.name}</span>
                    )}
                </div>

                {can.update ? (
                    <SaveIndicator status={status} onRetry={() => void save()} />
                ) : (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-300">
                        <Eye className="size-3" /> View only
                    </span>
                )}

                <div className="ml-auto flex items-center gap-1 md:gap-2">
                    <div className="hidden -space-x-2 sm:flex">
                        {members.map((member) => (
                            <Avatar key={member.id} name={member.name} />
                        ))}
                    </div>
                    <Button variant="ghost" onClick={() => setHistory(true)}>
                        <History aria-hidden="true" className="size-4" />{' '}
                        <span className="sr-only sm:not-sr-only">History</span>
                    </Button>
                    {can.share && (
                        <Button onClick={() => setSharing(true)}>
                            <Share2 aria-hidden="true" className="size-4" />{' '}
                            <span className="sr-only sm:not-sr-only">Share</span>
                        </Button>
                    )}
                    {can.delete && (
                        <IconButton
                            onClick={() =>
                                confirm(`Delete ${drawing.name}? This cannot be undone.`) &&
                                router.delete(`/drawings/${drawing.id}`)
                            }
                            label="Delete drawing"
                            className="hover:text-red-700 dark:hover:text-red-400"
                        >
                            <Trash2 className="size-4" />
                        </IconButton>
                    )}
                    <IconButton onClick={toggle} label={dark ? 'Switch to light theme' : 'Switch to dark theme'}>
                        {dark ? <Sun className="size-4" /> : <Moon className="size-4" />}
                    </IconButton>
                </div>
            </header>

            <div className="relative min-h-0 flex-1">
                <Suspense
                    fallback={
                        <div className="flex h-full items-center justify-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                            <Loader2 aria-hidden="true" className="size-4 animate-spin" /> Loading editor…
                        </div>
                    }
                >
                    <Editor
                        excalidrawAPI={(instance) => (api.current = instance)}
                        initialData={initialData}
                        onChange={onChange}
                        onPointerUpdate={pointer}
                        theme={dark ? 'dark' : 'light'}
                        viewModeEnabled={!can.update}
                        name={drawing.name}
                        UIOptions={{ canvasActions: { loadScene: can.update, clearCanvas: can.update } }}
                    />
                </Suspense>
            </div>
            <Modal open={history} onClose={() => setHistory(false)} title="Version history" wide>
                {history && (
                    <VersionHistory drawingId={drawing.id} dark={dark} onRestore={can.update ? restore : undefined} />
                )}
            </Modal>
            <Modal open={sharing} onClose={() => setSharing(false)} title={`Share ${drawing.name}`}>
                <ShareForm base={`/drawings/${drawing.id}`} members={shares} />
            </Modal>
            <Toast />
        </div>
    );
}

function parseScene(scene: string) {
    const data = JSON.parse(scene);
    // Excalidraw expects collaborators as a Map; JSON turns it into an object.
    return { ...data, appState: { ...data.appState, collaborators: new Map() } };
}

interface Version {
    id: number;
    reason: 'autosave' | 'ai_edit' | 'restore';
    user: string | null;
    created_at: string;
}

// A version holds the scene from before a change, so each entry reads as that change.
const changeLabels: Record<Version['reason'], string> = {
    autosave: 'Edited',
    ai_edit: 'Edited by AI',
    restore: 'Restored an older version',
};

function VersionHistory({
    drawingId,
    dark,
    onRestore,
}: {
    drawingId: number;
    dark: boolean;
    onRestore?: (versionId: number) => Promise<void>;
}) {
    const base = `/drawings/${drawingId}/versions`;
    const [versions, setVersions] = useState<Version[] | null>(null);
    const [selected, setSelected] = useState(0);
    const [preview, setPreview] = useState<SVGSVGElement | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [restoring, setRestoring] = useState(false);
    const frame = useRef<HTMLDivElement>(null);
    const chosen = versions?.[selected];

    useEffect(() => {
        request<{ versions: Version[] }>('GET', base)
            .then(({ versions }) => setVersions(versions))
            .catch(() => setError('Could not load the version history. Close this dialog and try again.'));
    }, [base]);

    useEffect(() => {
        if (!chosen) return;
        setPreview(null);
        let current = true;
        request<{ scene: string }>('GET', `${base}/${chosen.id}`)
            .then(({ scene }) => {
                const { elements = [], appState, files = {} } = parseScene(scene);
                return toSvg({
                    elements: elements.filter((e: { isDeleted?: boolean }) => !e.isDeleted),
                    appState: { ...appState, exportBackground: true, exportWithDarkMode: dark },
                    files,
                });
            })
            .then((svg) => current && setPreview(svg))
            .catch(() => current && setError('Could not load this version. Close this dialog and try again.'));
        return () => {
            current = false;
        };
    }, [base, chosen, dark]);

    useEffect(() => {
        if (!frame.current || !preview) return;
        preview.setAttribute('class', 'mx-auto h-auto max-h-full max-w-full');
        frame.current.replaceChildren(preview);
    }, [preview]);

    const restore = async () => {
        if (!chosen || !onRestore) return;
        setRestoring(true);
        try {
            await onRestore(chosen.id);
        } catch {
            setError('The restore failed. The drawing was not changed.');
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
                and on every restore.
            </p>
        );
    }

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
                <p className="text-xs text-zinc-600 dark:text-zinc-400">The drawing before this change:</p>
                <div className="flex h-[48vh] min-h-48 items-center justify-center overflow-hidden rounded-lg p-2 ring-1 ring-zinc-200 dark:ring-zinc-800">
                    {preview ? (
                        <div ref={frame} className="flex h-full w-full items-center justify-center" />
                    ) : (
                        <p className="flex items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                            <Loader2 aria-hidden="true" className="size-4 animate-spin" /> Loading preview…
                        </p>
                    )}
                </div>
                {onRestore && (
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <p className="text-xs text-zinc-600 dark:text-zinc-400">
                            Restoring keeps the current drawing in the history, so you can undo it here.
                        </p>
                        <Button onClick={restore} disabled={!preview || restoring}>
                            {restoring ? 'Restoring…' : 'Restore to before this change'}
                        </Button>
                    </div>
                )}
            </div>
        </div>
    );
}

type Versioned = readonly { id: string; version: number }[];

// Ids as well as versions, so an imported scene whose versions happen to add up the same still counts as a change.
const sceneVersion = (elements: Versioned) => elements.map((e) => `${e.id}:${e.version}`).join();

// ponytail: rendered on every save (~100ms); throttle it if long sessions feel it.
/** A small PNG of the scene for the drawings list, as base64; empty when the canvas is empty. */
async function thumbnail(editor: ExcalidrawImperativeAPI): Promise<string | undefined> {
    const elements = editor.getSceneElements();
    if (elements.length === 0) return '';
    try {
        const blob = await toBlob({
            elements,
            files: editor.getFiles(),
            appState: { ...editor.getAppState(), exportBackground: true, exportWithDarkMode: false },
            maxWidthOrHeight: 640,
            mimeType: 'image/png',
        });
        const bytes = new Uint8Array(await blob.arrayBuffer());
        let binary = '';
        for (const byte of bytes) binary += String.fromCharCode(byte);
        return btoa(binary);
    } catch {
        // A missing preview only costs the thumbnail; the scene still saves.
        return undefined;
    }
}

async function request<T = unknown>(method: string, url: string, body?: unknown): Promise<T> {
    const xsrf = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)?.[1];
    const response = await fetch(url, {
        method,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            ...(xsrf ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) } : {}),
        },
        body: body === undefined ? undefined : JSON.stringify(body),
    });
    if (!response.ok) throw new Error(`Request failed: ${response.status}`);
    return (await response.json()) as T;
}

function SaveIndicator({ status, onRetry }: { status: Status; onRetry: () => void }) {
    const map = {
        saved: { icon: Cloud, label: 'Saved', className: 'text-emerald-700 dark:text-emerald-400' },
        unsaved: { icon: Cloud, label: 'Unsaved changes', className: 'text-zinc-600 dark:text-zinc-400' },
        saving: { icon: Loader2, label: 'Saving…', className: 'text-zinc-600 dark:text-zinc-400 [&>svg]:animate-spin' },
        error: { icon: CloudOff, label: 'Save failed', className: 'text-red-700 dark:text-red-400' },
    }[status];

    return (
        <span role="status" className={`inline-flex shrink-0 items-center gap-1 text-xs ${map.className}`}>
            <map.icon aria-hidden="true" className="size-3.5" />{' '}
            <span className="sr-only sm:not-sr-only">{map.label}</span>
            {status === 'error' && (
                <button type="button" onClick={onRetry} className="font-medium underline">
                    Retry
                </button>
            )}
        </span>
    );
}

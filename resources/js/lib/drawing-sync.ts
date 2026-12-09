import type { ExcalidrawElement } from '@excalidraw/excalidraw/element/types';
import type { BinaryFiles, Collaborator, ExcalidrawImperativeAPI, SocketId } from '@excalidraw/excalidraw/types';
import { useEchoPresence } from '@laravel/echo-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { colorFor } from '../components/ui';
import type { ReverbClient } from '../types';
import { type Collaborator as Member, connect } from './collab';

const SHARE_EVERY_MS = 50;
// Reverb drops client events above 10 KB; an element bigger than this is fetched from the server instead.
const MAX_WHISPER_BYTES = 8_000;

type Element = ExcalidrawElement;

/** Excalidraw's own rule: the higher `version` wins, and on a tie the lower `versionNonce`. */
export function reconcile(local: readonly Element[], remote: readonly Element[]): Element[] {
    const merged = new Map(local.map((element) => [element.id, element]));
    for (const theirs of remote) {
        const ours = merged.get(theirs.id);
        if (
            !ours ||
            theirs.version > ours.version ||
            (theirs.version === ours.version && theirs.versionNonce < ours.versionNonce)
        ) {
            merged.set(theirs.id, theirs);
        }
    }
    return [...merged.values()];
}

/** Splits elements into whispers under Reverb's size limit; returns the elements too big for any whisper. */
function batches(elements: Element[]): { batches: Element[][]; tooBig: boolean } {
    const result: Element[][] = [];
    let batch: Element[] = [];
    let size = 0;
    let tooBig = false;

    for (const element of elements) {
        const bytes = JSON.stringify(element).length;
        if (bytes > MAX_WHISPER_BYTES) {
            tooBig = true;
            continue;
        }
        if (size + bytes > MAX_WHISPER_BYTES && batch.length) {
            result.push(batch);
            batch = [];
            size = 0;
        }
        batch.push(element);
        size += bytes;
    }
    if (batch.length) result.push(batch);

    return { batches: result, tooBig };
}

interface Pointer {
    id: number;
    name: string;
    pointer: { x: number; y: number; tool: 'pointer' | 'laser' };
    button: 'up' | 'down';
    selectedElementIds: Record<string, true>;
}

/**
 * Live collaboration for a drawing over its presence channel: changed elements and pointers travel as client
 * whispers and are reconciled by element version. The server save stays the source of truth; anything too big
 * to whisper (long strokes, images) and every rejoin is caught up from it.
 */
export function useDrawingSync({
    drawingId,
    user,
    reverb,
    api,
    fetchScene,
    onRemote,
}: {
    drawingId: number;
    user: { id: number; name: string };
    reverb: ReverbClient;
    api: React.RefObject<ExcalidrawImperativeAPI | null>;
    fetchScene: () => Promise<{ elements?: Element[]; files?: BinaryFiles }>;
    onRemote: (elements: readonly Element[]) => void;
}) {
    connect(reverb);
    const { channel } = useEchoPresence(`drawing.${drawingId}`);
    const [members, setMembers] = useState<Member[]>([]);
    const sent = useRef(new Map<string, number>());
    const pendingReload = useRef(false);
    const shareTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
    const lastPointer = useRef(0);
    const peers = useRef(new Map<SocketId, Collaborator>());

    const apply = useCallback(
        (remote: readonly Element[], files?: BinaryFiles) => {
            const editor = api.current;
            if (!editor) return;
            if (files) editor.addFiles(Object.values(files));
            for (const element of remote) sent.current.set(element.id, element.version);

            const merged = reconcile(editor.getSceneElementsIncludingDeleted(), remote);
            onRemote(merged);
            // Remote changes stay out of this user's undo history.
            editor.updateScene({ elements: merged, captureUpdate: 'NEVER' });
        },
        [api, onRemote],
    );

    const catchUp = useCallback(async () => {
        try {
            const { elements = [], files } = await fetchScene();
            apply(elements, files);
        } catch {
            // The next save or rejoin catches up again.
        }
    }, [apply, fetchScene]);

    /** Sends the elements changed since the last share, at most every 50 ms. */
    const share = useCallback(() => {
        shareTimer.current ??= setTimeout(() => {
            shareTimer.current = undefined;
            const presence = channel();
            const editor = api.current;
            if (!presence || !editor) return;

            const changed = editor
                .getSceneElementsIncludingDeleted()
                .filter((element) => sent.current.get(element.id) !== element.version);
            for (const element of changed) sent.current.set(element.id, element.version);

            const split = batches(changed);
            for (const batch of split.batches) presence.whisper('elements', { elements: batch });
            if (split.tooBig) pendingReload.current = true;
        }, SHARE_EVERY_MS);
    }, [api, channel]);

    /** Call after a successful save: collaborators fetch whatever was too big to whisper. */
    const saved = useCallback(
        (force = false) => {
            if (!force && !pendingReload.current) return;
            pendingReload.current = false;
            channel()?.whisper('saved', {});
        },
        [channel],
    );

    const pointer = useCallback(
        (payload: { pointer: Pointer['pointer']; button: Pointer['button'] }) => {
            const now = Date.now();
            if (now - lastPointer.current < SHARE_EVERY_MS) return;
            lastPointer.current = now;
            channel()?.whisper('pointer', {
                id: user.id,
                name: user.name,
                ...payload,
                selectedElementIds: api.current?.getAppState().selectedElementIds ?? {},
            } satisfies Pointer);
        },
        [api, channel, user.id, user.name],
    );

    useEffect(() => {
        const presence = channel();
        if (!presence) return;

        const showPeers = () => api.current?.updateScene({ collaborators: new Map(peers.current) });
        const drop = (id: number) => {
            peers.current.delete(String(id) as SocketId);
            showPeers();
        };

        presence
            .here((list: Member[]) => {
                setMembers(list);
                void catchUp();
            })
            .joining((member: Member) => setMembers((list) => [...list.filter((m) => m.id !== member.id), member]))
            .leaving((member: Member) => {
                setMembers((list) => list.filter((m) => m.id !== member.id));
                drop(member.id);
            })
            .listenForWhisper('elements', ({ elements }: { elements: Element[] }) => apply(elements))
            .listenForWhisper('saved', () => void catchUp())
            // An AI tool edited the drawing on the server.
            .listen('.scene.saved', () => void catchUp())
            .listenForWhisper('pointer', (event: Pointer) => {
                peers.current.set(String(event.id) as SocketId, {
                    id: String(event.id),
                    username: event.name,
                    pointer: event.pointer,
                    button: event.button,
                    selectedElementIds: event.selectedElementIds,
                    color: { background: colorFor(event.name, 0.25, 50), stroke: colorFor(event.name, 1, 50) },
                });
                showPeers();
            });
    }, [channel, api, apply, catchUp]);

    useEffect(() => () => clearTimeout(shareTimer.current), []);

    return { members, share, saved, pointer, apply };
}

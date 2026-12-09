import { configureEcho, echo, echoIsConfigured, useEchoPresence } from '@laravel/echo-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Awareness, applyAwarenessUpdate, encodeAwarenessUpdate, removeAwarenessStates } from 'y-protocols/awareness';
import * as Y from 'yjs';

import { colorFor } from '../components/ui';
import type { ReverbClient } from '../types';

export interface Collaborator {
    id: number;
    name: string;
    editor: boolean;
}

export type SaveStatus = 'saved' | 'saving' | 'offline';

export const REMOTE = 'remote';
const FLUSH_DELAY = 150;

/**
 * Keeps a Yjs document in sync with the server. Local edits are sent to the server, which merges them
 * and relays them over the diagram's presence channel; cursors travel as client whispers.
 */
export function useCollab(
    diagramId: number,
    initialState: string,
    user: { id: number; name: string },
    reverb: ReverbClient,
) {
    connect(reverb);
    const { doc, awareness } = useMemo(() => {
        const doc = new Y.Doc();
        if (initialState) Y.applyUpdate(doc, fromBase64(initialState), REMOTE);

        const awareness = new Awareness(doc);
        awareness.setLocalStateField('user', {
            name: user.name,
            // Mid lightness so the remote caret shows on both themes.
            color: colorFor(user.name, 1, 50),
            colorLight: colorFor(user.name, 0.2, 50),
        });

        return { doc, awareness };
    }, [diagramId]); // eslint-disable-line react-hooks/exhaustive-deps

    const [members, setMembers] = useState<Collaborator[]>([]);
    const [status, setStatus] = useState<SaveStatus>('saved');
    const { channel } = useEchoPresence(`diagram.${diagramId}`);
    const pending = useRef<Uint8Array[]>([]);

    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | undefined;
        let disposed = false;

        const flush = async () => {
            timer = undefined;
            if (pending.current.length === 0) return;

            const updates = pending.current;
            pending.current = [];
            setStatus('saving');

            try {
                await request('PUT', `/diagrams/${diagramId}/state`, { update: toBase64(Y.mergeUpdates(updates)) });
                if (pending.current.length === 0) setStatus('saved');
            } catch {
                pending.current = [...updates, ...pending.current];
                setStatus('offline');
                if (!disposed) timer = setTimeout(() => void flush(), 2000);
            }
        };

        const onUpdate = (update: Uint8Array, origin: unknown) => {
            if (origin === REMOTE) return;
            pending.current.push(update);
            timer ??= setTimeout(() => void flush(), FLUSH_DELAY);
        };

        doc.on('update', onUpdate);

        return () => {
            disposed = true;
            doc.off('update', onUpdate);
            if (timer) clearTimeout(timer);
            void flush();
        };
    }, [doc, diagramId]);

    useEffect(() => {
        const presence = channel();
        if (!presence) return;

        const resync = async () => {
            try {
                const { state } = await request<{ state: string }>('GET', `/diagrams/${diagramId}/state`);
                Y.applyUpdate(doc, fromBase64(state), REMOTE);
            } catch {
                setStatus('offline');
            }
        };

        const shareAwareness = (clients = [doc.clientID]) => {
            presence.whisper('awareness', { update: toBase64(encodeAwarenessUpdate(awareness, clients)) });
        };

        const onAwareness = (
            { added, updated, removed }: { added: number[]; updated: number[]; removed: number[] },
            origin: unknown,
        ) => {
            if (origin === REMOTE) return;
            shareAwareness([...added, ...updated, ...removed]);
        };

        awareness.on('update', onAwareness);

        presence
            .here((list: Collaborator[]) => {
                setMembers(list);
                void resync();
                shareAwareness();
            })
            .joining((member: Collaborator) => {
                setMembers((list) => [...list.filter((m) => m.id !== member.id), member]);
                shareAwareness();
            })
            .leaving((member: Collaborator) => {
                setMembers((list) => list.filter((m) => m.id !== member.id));
                const stale = [...awareness.getStates().entries()]
                    .filter(([, state]) => (state.user as { name?: string } | undefined)?.name === member.name)
                    .map(([client]) => client);
                removeAwarenessStates(awareness, stale, REMOTE);
            })
            .listen('.doc.update', (event: { update: string }) => Y.applyUpdate(doc, fromBase64(event.update), REMOTE))
            .listen('.doc.reload', () => void resync())
            .listenForWhisper('awareness', (event: { update: string }) =>
                applyAwarenessUpdate(awareness, fromBase64(event.update), REMOTE),
            );

        return () => {
            awareness.off('update', onAwareness);
        };
    }, [channel, doc, awareness, diagramId]);

    useEffect(() => () => awareness.destroy(), [awareness]);

    return { doc, awareness, members, status };
}

export async function request<T = unknown>(method: string, url: string, body?: unknown): Promise<T> {
    const xsrf = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)?.[1];

    const response = await fetch(url, {
        method,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            ...(xsrf ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) } : {}),
            ...(echo().socketId() ? { 'X-Socket-ID': echo().socketId()! } : {}),
        },
        body: body === undefined ? undefined : JSON.stringify(body),
    });

    if (!response.ok) throw new Error(`Request failed: ${response.status}`);

    return (await response.json()) as T;
}

function toBase64(bytes: Uint8Array) {
    let binary = '';
    for (const byte of bytes) binary += String.fromCharCode(byte);
    return btoa(binary);
}

function fromBase64(value: string) {
    return Uint8Array.from(atob(value), (char) => char.charCodeAt(0));
}

// Read at runtime from the server so one image works on any domain; Echo connects lazily on first use.
export function connect(reverb: ReverbClient) {
    if (echoIsConfigured()) return;

    const scheme = reverb.scheme ?? location.protocol.replace(':', '');
    const port = reverb.port ?? (Number(location.port) || (scheme === 'https' ? 443 : 80));

    configureEcho({
        broadcaster: 'reverb',
        key: reverb.key ?? '',
        wsHost: reverb.host ?? location.hostname,
        wsPort: port,
        wssPort: port,
        forceTLS: scheme === 'https',
        enabledTransports: ['ws', 'wss'],
        namespace: false,
    });
}

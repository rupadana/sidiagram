import { ViewportPortal, useReactFlow, useViewport } from '@xyflow/react';
import { useEffect, useRef, useState } from 'react';
import type { Awareness } from 'y-protocols/awareness';

import { colorFor } from './ui';

/** What each collaborator shares beyond y-codemirror's text `cursor`: where they point on the canvas, what they do, what they say. */
export interface Peer {
    user?: { name: string };
    pointer?: { x: number; y: number } | null;
    activity?: string | null;
    chat?: string | null;
}

const POINTER_EVERY_MS = 50;
const CHAT_LINGERS_MS = 4000;

export function usePeers(awareness: Awareness): [number, Peer][] {
    const [peers, setPeers] = useState<[number, Peer][]>([]);

    useEffect(() => {
        const sync = () =>
            setPeers(
                [...awareness.getStates().entries()].filter(
                    ([client, state]) => client !== awareness.clientID && (state as Peer).user,
                ) as [number, Peer][],
            );
        sync();
        awareness.on('change', sync);
        return () => awareness.off('change', sync);
    }, [awareness]);

    return peers;
}

function Pointer({ name, peer, zoom }: { name: string; peer: Peer; zoom: number }) {
    const color = colorFor(name);
    const label = peer.activity ? `${name} · ${peer.activity}` : name;

    return (
        <div
            className="pointer-events-none absolute top-0 left-0 transition-transform duration-75 ease-linear motion-reduce:transition-none"
            style={{
                transform: `translate(${peer.pointer!.x}px, ${peer.pointer!.y}px) scale(${1 / zoom})`,
                transformOrigin: '0 0',
            }}
        >
            <svg width="18" height="20" viewBox="0 0 18 20" aria-hidden="true">
                <path
                    d="M1 1l6 17 2.5-7L17 8.5z"
                    fill={color}
                    stroke="white"
                    strokeWidth="1.5"
                    strokeLinejoin="round"
                />
            </svg>
            <div
                className="ml-4 max-w-64 rounded-lg px-2 py-1 text-xs font-medium whitespace-pre-wrap text-white shadow-md"
                style={{ background: color }}
            >
                {peer.chat ? (
                    <>
                        <span className="block text-[11px] opacity-80">{name}</span>
                        <span className="text-sm">{peer.chat}</span>
                    </>
                ) : (
                    label
                )}
            </div>
        </div>
    );
}

/** Remote pointers on the canvas, drawn in flow coordinates so they line up at any pan and zoom. */
export function Cursors({ awareness }: { awareness: Awareness }) {
    const peers = usePeers(awareness);
    const { zoom } = useViewport();

    return (
        <ViewportPortal>
            {peers
                .filter(([, peer]) => peer.pointer)
                .map(([client, peer]) => (
                    <Pointer key={client} name={peer.user!.name} peer={peer} zoom={zoom} />
                ))}
        </ViewportPortal>
    );
}

const typing = (target: EventTarget | null) =>
    target instanceof HTMLElement &&
    (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));

/**
 * Shares this user's canvas pointer, and opens cursor chat on `/` the way Figma does:
 * the message shows beside the pointer for everyone while it is typed, and lingers a few seconds after Enter.
 */
export function CursorChat({
    awareness,
    surface,
}: {
    awareness: Awareness;
    surface: React.RefObject<HTMLElement | null>;
}) {
    const { screenToFlowPosition } = useReactFlow();
    const [chat, setChat] = useState<{ x: number; y: number } | null>(null);
    const screen = useRef<{ x: number; y: number } | null>(null);
    const linger = useRef<ReturnType<typeof setTimeout>>(undefined);

    useEffect(() => {
        const element = surface.current;
        if (!element) return;
        let last = 0;
        let pending: ReturnType<typeof setTimeout> | undefined;

        const move = (event: PointerEvent) => {
            screen.current = { x: event.clientX, y: event.clientY };
            const send = () => {
                last = Date.now();
                pending = undefined;
                if (!screen.current) return;
                const { x, y } = screenToFlowPosition(screen.current);
                awareness.setLocalStateField('pointer', { x: Math.round(x), y: Math.round(y) });
            };
            if (Date.now() - last >= POINTER_EVERY_MS) send();
            else pending ??= setTimeout(send, POINTER_EVERY_MS);
        };
        const leave = () => {
            clearTimeout(pending);
            pending = undefined;
            screen.current = null;
            awareness.setLocalStateField('pointer', null);
        };
        const open = (event: KeyboardEvent) => {
            if (event.key !== '/' || typing(event.target) || !screen.current) return;
            event.preventDefault();
            clearTimeout(linger.current);
            setChat(screen.current);
        };

        element.addEventListener('pointermove', move);
        element.addEventListener('pointerleave', leave);
        window.addEventListener('keydown', open);
        return () => {
            clearTimeout(pending);
            element.removeEventListener('pointermove', move);
            element.removeEventListener('pointerleave', leave);
            window.removeEventListener('keydown', open);
        };
    }, [awareness, surface, screenToFlowPosition]);

    const close = (keep: boolean) => {
        setChat(null);
        clearTimeout(linger.current);
        if (keep) linger.current = setTimeout(() => awareness.setLocalStateField('chat', null), CHAT_LINGERS_MS);
        else awareness.setLocalStateField('chat', null);
    };

    if (!chat) return null;

    return (
        <input
            autoFocus
            maxLength={140}
            aria-label="Cursor chat message, Enter to send, Escape to close"
            placeholder="Say something"
            onChange={(e) => awareness.setLocalStateField('chat', e.currentTarget.value || null)}
            onKeyDown={(e) => {
                if (e.key === 'Enter') close(e.currentTarget.value !== '');
                if (e.key === 'Escape') close(false);
            }}
            onBlur={(e) => close(e.currentTarget.value !== '')}
            style={{ left: chat.x + 16, top: chat.y + 16 }}
            className="fixed z-50 w-60 rounded-lg bg-zinc-900 px-3 py-2 text-sm text-white shadow-lg outline-2 outline-offset-2 outline-teal-600 placeholder:text-zinc-400 dark:bg-white dark:text-zinc-900 dark:placeholder:text-zinc-500"
        />
    );
}

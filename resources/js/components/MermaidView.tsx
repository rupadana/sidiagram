import { toPng } from 'html-to-image';
import { Minus, Plus, Scan } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type * as Y from 'yjs';

import type { ParseError } from '../lib/dbml';
import { IconButton } from './ui';

let renders = 0;

/** Draws a Mermaid diagram from the shared source, keeping the last good drawing while the source has errors. */
export default function MermaidView({
    source,
    dark,
    host,
    onError,
}: {
    source: Y.Text;
    dark: boolean;
    host: React.RefObject<HTMLDivElement | null>;
    onError: (error: ParseError | null) => void;
}) {
    const [zoom, setZoom] = useState(1);
    const report = useRef(onError);
    report.current = onError;

    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | undefined;
        let cancelled = false;

        let id = '';
        const draw = async () => {
            // Loaded on first use: Mermaid is large and only Mermaid diagrams need it.
            const { default: mermaid } = await import('mermaid');
            mermaid.initialize({
                startOnLoad: false,
                securityLevel: 'strict',
                suppressErrorRendering: true,
                theme: dark ? 'dark' : 'default',
                fontFamily: 'inherit',
            });
            try {
                id = `mermaid-${++renders}`;
                const { svg } = await mermaid.render(id, source.toJSON());
                if (cancelled || !host.current) return;
                host.current.innerHTML = svg;
                report.current(null);
            } catch (error) {
                // A failed render can leave its scratch element behind in the body.
                document.getElementById(`d${id}`)?.remove();
                if (cancelled) return;
                const message = error instanceof Error ? error.message : String(error);
                const line = message.match(/line (\d+)/i);
                report.current({
                    message: describe(message),
                    line: line ? Number(line[1]) : null,
                });
            }
        };

        const changed = () => {
            clearTimeout(timer);
            timer = setTimeout(() => void draw(), 250);
        };

        void draw();
        source.observe(changed);
        return () => {
            cancelled = true;
            clearTimeout(timer);
            source.unobserve(changed);
        };
    }, [source, dark, host]);

    const step = (by: number) => setZoom((value) => Math.min(4, Math.max(0.25, Math.round((value + by) * 100) / 100)));

    return (
        <div className="relative h-full">
            <div className="h-full overflow-auto p-6">
                <div
                    ref={host}
                    style={{ zoom }}
                    className="mx-auto w-fit [&_svg]:h-auto [&_svg]:max-w-none"
                    role="img"
                    aria-label="Mermaid diagram"
                />
            </div>
            <div className="absolute bottom-4 left-4 flex flex-col rounded-lg bg-white shadow-md ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-800">
                <IconButton label="Zoom in" onClick={() => step(0.25)}>
                    <Plus className="size-4" />
                </IconButton>
                <IconButton label="Zoom out" onClick={() => step(-0.25)}>
                    <Minus className="size-4" />
                </IconButton>
                <IconButton label="Reset zoom" onClick={() => setZoom(1)}>
                    <Scan className="size-4" />
                </IconButton>
            </div>
        </div>
    );
}

/** Mermaid's parser lists every token it expected; the one it found says more. */
function describe(message: string): string {
    const got = message.match(/got '([^']+)'/);
    if (got) return got[1] === 'EOF' ? 'The diagram ends too early.' : `Unexpected ${got[1].toLowerCase()} here.`;
    const first = message.split('\n')[0].replace(/^Parse error on line \d+:?\s*/i, '');
    return first || 'Mermaid cannot read this diagram.';
}

/** The drawn diagram as a PNG data URL, fitted into `fit` (width, height) when given. */
export async function mermaidPng(
    host: HTMLElement,
    background: string,
    fit?: [number, number],
): Promise<string | null> {
    const svg = host.querySelector('svg');
    if (!svg) return null;
    const full = await toPng(svg as unknown as HTMLElement, { backgroundColor: background, pixelRatio: fit ? 1 : 2 });
    if (!fit) return full;

    const image = new Image();
    image.src = full;
    await image.decode();
    const [width, height] = fit;
    const scale = Math.min((width * 0.9) / image.width, (height * 0.9) / image.height, 1);
    const canvas = Object.assign(document.createElement('canvas'), { width, height });
    const context = canvas.getContext('2d')!;
    context.fillStyle = background;
    context.fillRect(0, 0, width, height);
    context.drawImage(
        image,
        (width - image.width * scale) / 2,
        (height - image.height * scale) / 2,
        image.width * scale,
        image.height * scale,
    );
    return canvas.toDataURL('image/png');
}

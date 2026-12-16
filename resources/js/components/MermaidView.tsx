import { Background, BackgroundVariant, Controls, ReactFlow } from '@xyflow/react';
import type { Node, NodeProps, ReactFlowInstance } from '@xyflow/react';
import { toPng } from 'html-to-image';
import { useEffect, useRef, useState } from 'react';
import type * as Y from 'yjs';

import type { ParseError } from '../lib/dbml';

type DrawingNode = Node<{ host: React.RefObject<HTMLDivElement | null> }, 'drawing'>;

function Drawing({ data }: NodeProps<DrawingNode>) {
    return (
        <div ref={data.host} className="[&_svg]:h-auto [&_svg]:max-w-none" role="img" aria-label="Mermaid diagram" />
    );
}

const nodeTypes = { drawing: Drawing };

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
    const [flow, setFlow] = useState<ReactFlowInstance<DrawingNode> | null>(null);
    const fitted = useRef(false);
    const [nodes] = useState<DrawingNode[]>(() => [
        {
            id: 'drawing',
            type: 'drawing',
            position: { x: 0, y: 0 },
            data: { host },
            draggable: false,
            selectable: false,
        },
    ]);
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
                if (!fitted.current && flow) {
                    fitted.current = true;
                    // Wait for React Flow to measure the new drawing before fitting it.
                    requestAnimationFrame(() => requestAnimationFrame(() => void flow.fitView()));
                }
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
    }, [source, dark, host, flow]);

    return (
        <ReactFlow
            nodes={nodes}
            nodeTypes={nodeTypes}
            nodesConnectable={false}
            minZoom={0.1}
            maxZoom={4}
            onInit={setFlow}
        >
            <Background variant={BackgroundVariant.Dots} gap={18} size={1} />
            <Controls showInteractive={false} />
        </ReactFlow>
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

import type { Node } from '@xyflow/react';

export const noteColors = ['yellow', 'pink', 'blue', 'green'] as const;
export type NoteColor = (typeof noteColors)[number];

/** A sticky note or frame drawn on the canvas, stored in the diagram's `Y.Map("canvas")`, outside the DBML. */
export interface CanvasItem {
    kind: 'note' | 'frame';
    x: number;
    y: number;
    width: number;
    height: number;
    text: string;
    color: NoteColor;
}

export type CanvasData = Pick<CanvasItem, 'text' | 'color'> & Record<string, unknown>;

export const sizes: Record<CanvasItem['kind'], { width: number; height: number }> = {
    note: { width: 200, height: 140 },
    frame: { width: 560, height: 360 },
};

/** Frames sit behind everything, so the tables and notes on top of them stay clickable; notes float above the tables. */
export function canvasNodes(items: Record<string, CanvasItem>): { frames: Node[]; notes: Node[] } {
    const nodes = Object.entries(items).map(([id, item]) => ({
        id,
        type: item.kind,
        position: { x: item.x, y: item.y },
        width: item.width,
        height: item.height,
        data: { text: item.text, color: item.color },
        zIndex: item.kind === 'frame' ? -1 : 1,
    }));

    return { frames: nodes.filter((n) => n.type === 'frame'), notes: nodes.filter((n) => n.type === 'note') };
}

/** Nodes lying wholly inside `frame`, which move along when the frame is dragged. */
export function insideFrame(frame: Node, nodes: Node[]): Node[] {
    const right = frame.position.x + (frame.width ?? 0);
    const bottom = frame.position.y + (frame.height ?? 0);

    return nodes.filter((node) => {
        if (node.id === frame.id) return false;
        const width = node.measured?.width ?? node.width ?? 0;
        const height = node.measured?.height ?? node.height ?? 0;

        return (
            node.position.x >= frame.position.x &&
            node.position.y >= frame.position.y &&
            node.position.x + width <= right &&
            node.position.y + height <= bottom
        );
    });
}

import { Parser } from '@dbml/core';
import { Graph, layout } from '@dagrejs/dagre';
import type { Edge, Node } from '@xyflow/react';

export interface Column {
    name: string;
    type: string;
    pk: boolean;
    unique: boolean;
    notNull: boolean;
    increment: boolean;
    note: string;
}

export interface TableData extends Record<string, unknown> {
    name: string;
    color: string | null;
    columns: Column[];
    note: string;
    line: number | null;
}

export interface Position {
    x: number;
    y: number;
}

export interface ParseError {
    message: string;
    line: number | null;
}

export type ParseResult = { nodes: Node<TableData>[]; edges: Edge[] } | { error: ParseError };

const COLUMN_GAP = 340;

/** Turns DBML into React Flow nodes and edges, placing tables without a saved position on a grid. */
export function parse(dbml: string, positions: Record<string, Position>): ParseResult {
    let database;
    try {
        database = Parser.parse(dbml, 'dbmlv2');
    } catch (error) {
        return { error: describe(error) };
    }

    const nodes: Node<TableData>[] = [];
    const edges: Edge[] = [];

    for (const schema of database.schemas) {
        for (const table of schema.tables) {
            const id = tableKey(schema.name, table.name);
            const index = nodes.length;

            nodes.push({
                id,
                type: 'table',
                position: positions[id] ?? { x: (index % 4) * COLUMN_GAP, y: Math.floor(index / 4) * 360 },
                data: {
                    name: id,
                    color: table.headerColor ?? null,
                    note: noteText(table.note),
                    line: (table.token as { start?: { line?: number } } | undefined)?.start?.line ?? null,
                    columns: table.fields.map((field) => ({
                        name: field.name,
                        type: field.type?.type_name ?? '',
                        pk: field.pk,
                        unique: field.unique,
                        notNull: field.not_null,
                        increment: field.increment,
                        note: noteText(field.note),
                    })),
                },
            });
        }

        for (const ref of schema.refs) {
            const [from, to] = ref.endpoints;
            if (!from || !to) continue;

            const source = tableKey(from.schemaName, from.tableName);
            const target = tableKey(to.schemaName, to.tableName);

            edges.push({
                id: `${source}.${from.fieldNames.join(',')}-${target}.${to.fieldNames.join(',')}`,
                source,
                target,
                sourceHandle: `${from.fieldNames[0]}-out`,
                targetHandle: `${to.fieldNames[0]}-in`,
                type: 'smoothstep',
                label: `${from.relation} : ${to.relation}`,
                // Colors are inline, not from CSS: the PNG export copies no CSS into the edges' SVG.
                // zinc-500 reads on both the light and the dark canvas.
                labelStyle: { fontSize: 10, fontWeight: 600, fill: '#ffffff' },
                labelBgStyle: { fill: '#71717a' },
                labelBgPadding: [4, 2],
                labelBgBorderRadius: 4,
                style: { strokeWidth: 1.5, stroke: '#71717a' },
            });
        }
    }

    return { nodes, edges };
}

export function tableKey(schema: string | null | undefined, table: string) {
    return !schema || schema === 'public' ? table : `${schema}.${table}`;
}

function noteText(note: unknown): string {
    if (typeof note === 'string') return note;
    if (note && typeof note === 'object' && 'value' in note && typeof note.value === 'string') return note.value;
    return '';
}

function describe(error: unknown): ParseError {
    const diag = (error as { diags?: { message?: string; location?: { start?: { line?: number } } }[] })?.diags?.[0];

    if (diag) {
        return { message: diag.message ?? 'Invalid DBML', line: diag.location?.start?.line ?? null };
    }

    return { message: error instanceof Error ? error.message : 'Invalid DBML', line: null };
}

/** Layered left-to-right layout, ranked along the edges, which leave a table's right side and enter the next one's left. */
export function arrange(nodes: Node[], edges: Edge[]): Record<string, Position> {
    const graph = new Graph().setGraph({ rankdir: 'LR', nodesep: 40, ranksep: 120 }).setDefaultEdgeLabel(() => ({}));
    const size = (node: Node) => ({ width: node.measured?.width ?? 240, height: node.measured?.height ?? 160 });

    for (const node of nodes) graph.setNode(node.id, size(node));
    for (const edge of edges) if (edge.source !== edge.target) graph.setEdge(edge.source, edge.target);

    layout(graph);

    return Object.fromEntries(
        nodes.map((node) => {
            const { x, y } = graph.node(node.id);
            const { width, height } = size(node);
            return [node.id, { x: Math.round(x - width / 2), y: Math.round(y - height / 2) }];
        }),
    );
}

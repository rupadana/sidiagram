import { Handle, Position } from '@xyflow/react';
import type { Node, NodeProps } from '@xyflow/react';
import { KeyRound } from 'lucide-react';
import { memo } from 'react';

import type { TableData } from '../lib/dbml';

// DBML headercolor is user-chosen, so pick the header text by luminance instead of assuming white.
function textOn(hex: string) {
    const match = /^#?([\da-f]{6})$/i.exec(hex.trim());
    if (!match) return 'white';
    const [r, g, b] = [0, 2, 4].map((i) => {
        const c = parseInt(match[1].slice(i, i + 2), 16) / 255;
        return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.179 ? '#09090b' : 'white';
}

function TableNode({ data, selected }: NodeProps<Node<TableData>>) {
    return (
        <div
            className={`min-w-56 overflow-hidden rounded-xl bg-white text-xs shadow-md ring-1 transition dark:bg-zinc-900 ${
                selected ? 'ring-2 ring-teal-600' : 'ring-zinc-200 dark:ring-zinc-700'
            }`}
            title={data.note || undefined}
        >
            <div
                className="flex items-center gap-2 bg-teal-700 px-3 py-2 font-semibold text-white"
                style={data.color ? { background: data.color, color: textOn(data.color) } : undefined}
            >
                {data.name}
            </div>
            <ul>
                {data.columns.map((column) => (
                    <li
                        key={column.name}
                        title={column.note || undefined}
                        className="relative flex items-center justify-between gap-6 border-t border-zinc-100 px-3 py-1.5 dark:border-zinc-800"
                    >
                        <Handle
                            type="target"
                            id={`${column.name}-in`}
                            position={Position.Left}
                            className="!size-2 !border-0 !bg-teal-500"
                        />
                        <span className="flex items-center gap-1.5 font-medium text-zinc-800 dark:text-zinc-200">
                            {column.pk && (
                                <KeyRound
                                    aria-label="Primary key"
                                    className="size-3 text-amber-700 dark:text-amber-500"
                                />
                            )}
                            {column.name}
                            {column.unique && !column.pk && (
                                <span
                                    title="Unique"
                                    className="text-[10px] font-semibold text-zinc-600 dark:text-zinc-400"
                                >
                                    UQ
                                </span>
                            )}
                        </span>
                        <span className="font-mono text-[11px] text-zinc-600 dark:text-zinc-400">
                            {column.type}
                            {column.notNull && (
                                <span title="Not null" className="ml-1 font-semibold text-zinc-600 dark:text-zinc-400">
                                    NN
                                </span>
                            )}
                        </span>
                        <Handle
                            type="source"
                            id={`${column.name}-out`}
                            position={Position.Right}
                            className="!size-2 !border-0 !bg-teal-500"
                        />
                    </li>
                ))}
            </ul>
        </div>
    );
}

export default memo(TableNode);

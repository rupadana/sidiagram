import { NodeResizer, NodeToolbar } from '@xyflow/react';
import type { Node, NodeProps } from '@xyflow/react';
import { Pencil } from 'lucide-react';
import { createContext, memo, useContext } from 'react';

import type { CanvasData, CanvasItem, NoteColor } from '../lib/canvas';
import { noteColors } from '../lib/canvas';

interface CanvasActions {
    editable: boolean;
    editing: string | null;
    setEditing: (id: string | null) => void;
    update: (id: string, patch: Partial<CanvasItem>) => void;
}

export const CanvasContext = createContext<CanvasActions>({
    editable: false,
    editing: null,
    setEditing: () => {},
    update: () => {},
});

// Sticky notes keep their paper colors in both themes, with dark text that stays above 4.5:1 on each.
const paper: Record<NoteColor, string> = {
    yellow: 'bg-amber-100',
    pink: 'bg-rose-100',
    blue: 'bg-sky-100',
    green: 'bg-emerald-100',
};

function EditableText({
    id,
    text,
    multiline,
    placeholder,
}: {
    id: string;
    text: string;
    multiline: boolean;
    placeholder: string;
}) {
    const { editing, setEditing, update } = useContext(CanvasContext);

    if (editing !== id) {
        return text ? <>{text}</> : <span className="opacity-60">{placeholder}</span>;
    }

    const save = (value: string) => {
        update(id, { text: value });
        setEditing(null);
    };
    const props = {
        autoFocus: true,
        defaultValue: text,
        'aria-label': placeholder,
        onBlur: (e: React.FocusEvent<HTMLInputElement | HTMLTextAreaElement>) => save(e.currentTarget.value),
        onKeyDown: (e: React.KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) => {
            if (e.key === 'Escape' || (e.key === 'Enter' && (!multiline || e.metaKey || e.ctrlKey))) {
                e.currentTarget.blur();
            }
        },
        className: 'nodrag nowheel w-full bg-transparent outline-none',
    };

    return multiline ? (
        <textarea {...props} className={`${props.className} h-full resize-none`} />
    ) : (
        <input {...props} />
    );
}

function Toolbar({ id, kind, color }: { id: string; kind: CanvasItem['kind']; color: NoteColor }) {
    const { setEditing, update } = useContext(CanvasContext);

    return (
        // The toolbar takes its node's z-index + 1 by default, which puts a frame's (z -1) under the canvas.
        <NodeToolbar
            style={{ zIndex: 1000 }}
            className="flex items-center gap-1 rounded-lg bg-white p-1 shadow-md ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-700"
        >
            <button
                type="button"
                onClick={() => setEditing(id)}
                className="inline-flex h-8 items-center gap-1.5 rounded-md px-2 text-xs font-medium text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800"
            >
                <Pencil aria-hidden="true" className="size-3.5" />
                {kind === 'note' ? 'Edit text' : 'Rename'}
            </button>
            {kind === 'note' && <span aria-hidden="true" className="mx-1 h-5 w-px bg-zinc-200 dark:bg-zinc-700" />}
            {kind === 'note' &&
                noteColors.map((option) => (
                    <button
                        key={option}
                        type="button"
                        onClick={() => update(id, { color: option })}
                        aria-label={`${option} note`}
                        title={`${option[0].toUpperCase()}${option.slice(1)}`}
                        aria-pressed={option === color}
                        className={`size-6 rounded-full ring-1 ring-zinc-400 aria-pressed:ring-2 aria-pressed:ring-zinc-900 dark:aria-pressed:ring-white ${paper[option]}`}
                    />
                ))}
        </NodeToolbar>
    );
}

export const NoteNode = memo(function NoteNode({ id, data, selected }: NodeProps<Node<CanvasData>>) {
    const { editable, setEditing, update } = useContext(CanvasContext);

    return (
        <>
            <NodeResizer
                isVisible={editable && selected}
                minWidth={120}
                minHeight={80}
                onResizeEnd={(_, size) => update(id, size)}
            />
            {editable && <Toolbar id={id} kind="note" color={data.color} />}
            <div
                onDoubleClick={() => editable && setEditing(id)}
                className={`h-full w-full overflow-hidden rounded-md p-3 text-sm whitespace-pre-wrap break-words text-zinc-900 shadow-md ring-1 ring-black/10 ${paper[data.color]} ${
                    selected ? 'ring-2 ring-teal-700' : ''
                }`}
            >
                <EditableText id={id} text={data.text} multiline placeholder="Write a note" />
            </div>
        </>
    );
});

export const FrameNode = memo(function FrameNode({ id, data, selected }: NodeProps<Node<CanvasData>>) {
    const { editable, setEditing, update } = useContext(CanvasContext);

    return (
        <>
            <NodeResizer
                isVisible={editable && selected}
                minWidth={200}
                minHeight={120}
                onResizeEnd={(_, size) => update(id, size)}
            />
            {editable && <Toolbar id={id} kind="frame" color={data.color} />}
            <div
                className={`h-full w-full rounded-xl border-2 border-dashed bg-zinc-500/5 ${editable ? 'cursor-grab active:cursor-grabbing' : ''} ${
                    selected
                        ? 'border-teal-700 dark:border-teal-400'
                        : 'border-zinc-400 hover:border-zinc-600 dark:border-zinc-600 dark:hover:border-zinc-400'
                }`}
            >
                <div
                    onDoubleClick={() => editable && setEditing(id)}
                    className="absolute -top-8 left-0 max-w-full truncate rounded-md px-2 py-1 text-sm font-semibold text-zinc-700 active:cursor-grabbing dark:text-zinc-200"
                >
                    <EditableText id={id} text={data.text} multiline={false} placeholder="Frame name" />
                </div>
            </div>
        </>
    );
});

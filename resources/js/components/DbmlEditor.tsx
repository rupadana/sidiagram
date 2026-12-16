import { HighlightStyle, StreamLanguage, syntaxHighlighting } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { indentWithTab } from '@codemirror/commands';
import { EditorView, keymap } from '@codemirror/view';
import { tags } from '@lezer/highlight';
import { basicSetup } from 'codemirror';
import { useEffect, useRef } from 'react';
import { yCollab } from 'y-codemirror.next';
import type { Awareness } from 'y-protocols/awareness';
import * as Y from 'yjs';

const KEYWORDS = /^(table|tablegroup|tablepartial|enum|ref|project|note|indexes|as|records)\b/i;
const SETTINGS =
    /^(pk|primary key|increment|not null|null|unique|default|ref|note|headercolor|delete|update|cascade|restrict|set null|no action)\b/i;

// ponytail: a small stream tokenizer instead of a full DBML grammar; @dbml/core still reports real syntax errors...
const dbml = StreamLanguage.define<{ inSettings: boolean }>({
    startState: () => ({ inSettings: false }),
    token(stream, state) {
        if (stream.eatSpace()) return null;
        if (stream.match('//')) {
            stream.skipToEnd();
            return 'comment';
        }
        if (
            stream.match(/^'''[\s\S]*?'''/) ||
            stream.match(/^'(?:[^'\\]|\\.)*'?/) ||
            stream.match(/^"(?:[^"\\]|\\.)*"?/)
        ) {
            return 'string';
        }
        if (stream.match(/^`[^`]*`?/)) return 'string';
        if (stream.eat('[')) {
            state.inSettings = true;
            return 'bracket';
        }
        if (stream.eat(']')) {
            state.inSettings = false;
            return 'bracket';
        }
        if (stream.match(/^[<>-]/)) return 'operator';
        if (stream.match(/^-?\d+(\.\d+)?/)) return 'number';
        if (state.inSettings && stream.match(SETTINGS)) return 'keyword';
        if (stream.sol() || stream.string.slice(0, stream.pos).trim() === '') {
            if (stream.match(KEYWORDS)) return 'keyword';
        }
        if (stream.match(/^[A-Za-z_][\w]*(\([^)]*\))?/)) {
            return stream.current().includes('(') || /^\s+[A-Za-z_]/.test(stream.string.slice(0, stream.start))
                ? 'typeName'
                : 'variableName';
        }
        stream.next();
        return null;
    },
});

const MERMAID_KEYWORDS =
    /^(flowchart|graph|sequenceDiagram|classDiagram|stateDiagram(-v2)?|erDiagram|gantt|pie|journey|gitGraph|mindmap|timeline|quadrantChart|requirementDiagram|C4Context|sankey-beta|xychart-beta|block-beta|architecture-beta|kanban|packet-beta|subgraph|end|direction|participant|actor|loop|alt|else|opt|par|and|critical|break|rect|note|activate|deactivate|class|state|section|title|dateFormat|axisFormat|style|classDef|linkStyle|click)\b/;

// ponytail: highlights keywords, strings, comments and arrows only; Mermaid itself reports syntax errors.
const mermaid = StreamLanguage.define<null>({
    startState: () => null,
    token(stream) {
        if (stream.eatSpace()) return null;
        if (stream.match('%%')) {
            stream.skipToEnd();
            return 'comment';
        }
        if (stream.match(/^"(?:[^"\\]|\\.)*"?/)) return 'string';
        if (
            stream.match(
                /^(<<?-+>>?|-+[->ox]+|=+>|-\.+->?|\|[^|]*\||[-=.]{2,}|[|}o]{1,2}--[|{o]{1,2}|[|}o]{1,2}\.\.[|{o]{1,2})/,
            )
        )
            return 'operator';
        if (stream.match(/^-?\d+(\.\d+)?/)) return 'number';
        if (stream.match(MERMAID_KEYWORDS)) return 'keyword';
        if (stream.match(/^[A-Za-z_][\w-]*/)) return 'variableName';
        stream.next();
        return null;
    },
});

const highlight = HighlightStyle.define([
    { tag: tags.keyword, color: 'var(--cm-keyword)', fontWeight: '600' },
    { tag: tags.string, color: 'var(--cm-string)' },
    { tag: tags.comment, color: 'var(--cm-comment)', fontStyle: 'italic' },
    { tag: tags.number, color: 'var(--cm-number)' },
    { tag: tags.typeName, color: 'var(--cm-type)' },
    { tag: tags.operator, color: 'var(--cm-operator)' },
]);

const theme = EditorView.theme({
    '&': { backgroundColor: 'transparent' },
    '.cm-gutters': { backgroundColor: 'transparent', border: 'none', color: 'var(--cm-comment)' },
    '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'rgb(20 184 166 / 0.08)' },
    // CodeMirror's default caret is black, invisible on the dark theme.
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'currentColor', borderLeftWidth: '2px' },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': {
        backgroundColor: 'rgb(20 184 166 / 0.25) !important',
    },
    // Remote name labels are white text on the caret color; a 45% black layer keeps them above 4.5:1.
    '.cm-ySelectionInfo': { backgroundImage: 'linear-gradient(rgb(0 0 0 / 0.45), rgb(0 0 0 / 0.45))' },
    // The focus ring moves to the host so it wraps the whole editor pane.
    '&.cm-focused': { outline: 'none' },
});

export default function DbmlEditor({
    text,
    awareness,
    readOnly,
    jump,
    language = 'dbml',
}: {
    language?: 'dbml' | 'mermaid';
    text: Y.Text;
    awareness: Awareness;
    readOnly: boolean;
    jump: { line: number } | null;
}) {
    const host = useRef<HTMLDivElement>(null);
    const view = useRef<EditorView | null>(null);

    useEffect(() => {
        if (!host.current) return;

        view.current = new EditorView({
            parent: host.current,
            state: EditorState.create({
                doc: text.toJSON(),
                extensions: [
                    basicSetup,
                    keymap.of([indentWithTab]),
                    language === 'mermaid' ? mermaid : dbml,
                    syntaxHighlighting(highlight),
                    theme,
                    EditorView.lineWrapping,
                    EditorState.readOnly.of(readOnly),
                    yCollab(text, awareness, { undoManager: new Y.UndoManager(text) }),
                ],
            }),
        });

        return () => view.current?.destroy();
    }, [text, awareness, readOnly, language]);

    useEffect(() => {
        const editor = view.current;
        if (!editor || !jump || jump.line > editor.state.doc.lines) return;

        const { from } = editor.state.doc.line(jump.line);
        editor.dispatch({
            selection: { anchor: from },
            effects: EditorView.scrollIntoView(from, { y: 'start', yMargin: 24 }),
        });
    }, [jump]);

    return (
        <div
            ref={host}
            className="h-full overflow-hidden focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-teal-600 dark:focus-within:outline-teal-400"
        />
    );
}

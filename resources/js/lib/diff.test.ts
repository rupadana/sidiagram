import { expect, test } from 'vite-plus/test';

import { diffLines, hunks } from './diff';

test('marks removed and added lines, removals first', () => {
    const lines = diffLines('a\nb\nc', 'a\nB\nc\nd');

    expect(lines.map((l) => `${l.kind}:${l.text}`)).toEqual(['same:a', 'del:b', 'add:B', 'same:c', 'add:d']);
});

test('keeps only changes and their nearby context', () => {
    const before = Array.from({ length: 20 }, (_, i) => `line ${i}`).join('\n');
    const after = before.replace('line 2\n', 'line two\n').replace('line 17', 'line seventeen');

    const groups = hunks(diffLines(before, after), 1);

    expect(groups).toHaveLength(2);
    expect(groups[0].map((l) => l.text)).toEqual(['line 1', 'line 2', 'line two', 'line 3']);
    expect(hunks(diffLines(before, before))).toEqual([]);
});

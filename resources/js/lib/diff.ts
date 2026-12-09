export interface DiffLine {
    kind: 'same' | 'add' | 'del';
    text: string;
    /** Line number in the newer text, or in the older one for a removed line. */
    line: number;
}

/** Line diff from the longest common subsequence; removals come before additions, as in git. */
export function diffLines(before: string, after: string): DiffLine[] {
    const a = before.split('\n');
    const b = after.split('\n');

    // ponytail: O(n·m) table; fine for DBML files of a few thousand lines, switch to Myers if they get bigger.
    const lcs = Array.from({ length: a.length + 1 }, () => Array.from({ length: b.length + 1 }, () => 0));
    for (let i = a.length - 1; i >= 0; i--) {
        for (let j = b.length - 1; j >= 0; j--) {
            lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
        }
    }

    const lines: DiffLine[] = [];
    let i = 0;
    let j = 0;
    while (i < a.length || j < b.length) {
        if (i < a.length && j < b.length && a[i] === b[j]) {
            lines.push({ kind: 'same', text: a[i], line: j + 1 });
            i++;
            j++;
        } else if (i < a.length && (j === b.length || lcs[i + 1][j] >= lcs[i][j + 1])) {
            lines.push({ kind: 'del', text: a[i], line: i + 1 });
            i++;
        } else {
            lines.push({ kind: 'add', text: b[j], line: j + 1 });
            j++;
        }
    }

    return lines;
}

/** Groups the changed lines with a few unchanged lines around them, dropping the rest. */
export function hunks(lines: DiffLine[], context = 2): DiffLine[][] {
    const changed = lines.map((line) => line.kind !== 'same');
    const keep = lines.map((_, i) => changed.slice(Math.max(0, i - context), i + context + 1).includes(true));

    const groups: DiffLine[][] = [];
    lines.forEach((line, i) => {
        if (!keep[i]) return;
        if (i === 0 || !keep[i - 1]) groups.push([]);
        groups[groups.length - 1].push(line);
    });

    return groups;
}

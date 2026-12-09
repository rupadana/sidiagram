import { ImageOff, LayoutGrid, List } from 'lucide-react';
import { useState } from 'react';

export type View = 'grid' | 'list';

/** Grid or list, remembered per browser under `key`. */
export function useListView(key: string): [View, (view: View) => void] {
    const [view, setView] = useState<View>(() =>
        typeof localStorage !== 'undefined' && localStorage.getItem(key) === 'list' ? 'list' : 'grid',
    );
    return [
        view,
        (next) => {
            setView(next);
            localStorage.setItem(key, next);
        },
    ];
}

export function ViewToggle({ view, onChange }: { view: View; onChange: (view: View) => void }) {
    const options = [
        { value: 'grid' as const, label: 'Grid', icon: LayoutGrid },
        { value: 'list' as const, label: 'List', icon: List },
    ];
    return (
        <div role="group" aria-label="Layout" className="flex rounded-lg p-0.5 ring-1 ring-zinc-300 dark:ring-zinc-700">
            {options.map((option) => (
                <button
                    key={option.value}
                    type="button"
                    aria-pressed={view === option.value}
                    onClick={() => onChange(option.value)}
                    className="flex min-h-9 items-center gap-1.5 rounded-md px-2.5 text-sm text-zinc-600 hover:text-zinc-900 aria-pressed:bg-zinc-200 aria-pressed:font-medium aria-pressed:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 dark:aria-pressed:bg-zinc-700 dark:aria-pressed:text-zinc-100"
                >
                    <option.icon aria-hidden="true" className="size-4" />
                    <span className="sr-only sm:not-sr-only">{option.label}</span>
                </button>
            ))}
        </div>
    );
}

/** A document's saved thumbnail; documents nobody has edited since previews existed show a note instead. */
export function Preview({ src }: { src: string }) {
    const [missing, setMissing] = useState(false);

    if (missing) {
        return (
            <div className="flex aspect-[16/10] flex-col items-center justify-center gap-1.5 bg-zinc-50 px-6 text-center text-xs text-zinc-600 dark:bg-zinc-800/50 dark:text-zinc-400">
                <ImageOff aria-hidden="true" className="size-5" />
                No preview yet. It appears after the next edit.
            </div>
        );
    }

    return (
        <img
            src={src}
            alt=""
            width={640}
            height={400}
            loading="lazy"
            onError={() => setMissing(true)}
            className="aspect-[16/10] w-full bg-zinc-100 object-contain dark:bg-zinc-950"
        />
    );
}

import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode, SelectHTMLAttributes } from 'react';
import { X } from 'lucide-react';
import { useEffect, useRef } from 'react';

const variants = {
    primary: 'bg-teal-700 text-white hover:bg-teal-800 active:bg-teal-900',
    secondary:
        'bg-white text-zinc-700 ring-1 ring-zinc-400 hover:bg-zinc-50 active:bg-zinc-100 dark:bg-zinc-900 dark:text-zinc-200 dark:ring-zinc-600 dark:hover:bg-zinc-800 dark:active:bg-zinc-700',
    ghost: 'text-zinc-600 hover:bg-zinc-100 active:bg-zinc-200 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:active:bg-zinc-700',
    danger: 'bg-red-700 text-white hover:bg-red-800 active:bg-red-900',
};

// Shared with links that look like buttons, so a link never wraps a <button>.
export const buttonClass = (variant: keyof typeof variants = 'primary') =>
    `inline-flex min-h-11 items-center justify-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium transition disabled:opacity-50 md:min-h-9 ${variants[variant]}`;

export function Button({
    variant = 'primary',
    className = '',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants }) {
    return <button className={`${buttonClass(variant)} ${className}`} {...props} />;
}

// Width lives on each control, so a caller's w-* never fights a built-in w-full.
const field =
    'rounded-lg border-0 bg-white px-3 py-2 text-sm ring-1 ring-zinc-500 placeholder:text-zinc-500 focus:ring-2 focus:ring-teal-600 focus:outline-none dark:bg-zinc-900 dark:placeholder:text-zinc-400';

export function Input({ className = '', ...props }: InputHTMLAttributes<HTMLInputElement>) {
    return <input className={`${field} ${className || 'w-full'}`} {...props} />;
}

export function Select({ className = '', ...props }: SelectHTMLAttributes<HTMLSelectElement>) {
    return <select className={`select ${field} ${className}`} {...props} />;
}

export function Field({ label, error, children }: { label: string; error?: string; children: ReactNode }) {
    return (
        <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium text-zinc-700 dark:text-zinc-300">{label}</span>
            {children}
            {error && <span className="text-xs text-red-600 dark:text-red-400">{error}</span>}
        </label>
    );
}

export function Modal({
    open,
    onClose,
    title,
    wide = false,
    children,
}: {
    open: boolean;
    onClose: () => void;
    title: string;
    wide?: boolean;
    children: ReactNode;
}) {
    const ref = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        if (!open) return ref.current?.close();

        ref.current?.showModal();
        ref.current?.querySelector<HTMLElement>('input, textarea, select')?.focus();
    }, [open]);

    return (
        <dialog
            ref={ref}
            onClose={onClose}
            className={`m-auto w-full ${wide ? 'max-w-4xl' : 'max-w-lg'} rounded-2xl bg-white p-0 text-zinc-900 shadow-2xl ring-1 ring-zinc-200 backdrop:bg-zinc-950/50 backdrop:backdrop-blur-sm dark:bg-zinc-900 dark:text-zinc-100 dark:ring-zinc-800`}
        >
            <div className="flex items-center justify-between border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
                <h2 className="text-sm font-semibold">{title}</h2>
                <IconButton onClick={onClose} label="Close dialog">
                    <X className="size-4" />
                </IconButton>
            </div>
            <div className="p-5">{children}</div>
        </dialog>
    );
}

export function Avatar({ name, className = '' }: { name: string; className?: string }) {
    return (
        <span
            title={name}
            style={{ background: colorFor(name) }}
            className={`inline-flex size-7 items-center justify-center rounded-full text-xs font-semibold text-white ring-2 ring-white dark:ring-zinc-950 ${className}`}
        >
            {name.slice(0, 1).toUpperCase()}
        </span>
    );
}

// Lightness 26% keeps white initials above 4.5:1 even for yellow hues, the brightest.
export function colorFor(seed: string, alpha = 1, lightness = 26) {
    let hash = 0;
    for (const char of seed) hash = (hash * 31 + char.charCodeAt(0)) | 0;
    return `hsl(${Math.abs(hash) % 360} 60% ${lightness}% / ${alpha})`;
}

/** Icon-only button: 44px tap target on touch screens, named for screen readers. */
export function IconButton({
    label,
    className = '',
    children,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
    return (
        <button
            type="button"
            aria-label={label}
            title={label}
            className={`inline-flex size-11 shrink-0 items-center justify-center rounded-lg text-zinc-600 transition hover:bg-zinc-100 hover:text-zinc-900 active:bg-zinc-200 md:size-9 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100 dark:active:bg-zinc-700 ${className}`}
            {...props}
        >
            <span aria-hidden="true" className="contents">
                {children}
            </span>
        </button>
    );
}

// Text wordmark styled as a diagram table header; no logo asset exists.
export function Wordmark({ name }: { name: string }) {
    return (
        <span className="inline-flex overflow-hidden rounded-md ring-1 ring-teal-700">
            <span className="bg-teal-700 px-2 py-1 font-mono text-sm font-medium text-white">{name}</span>
        </span>
    );
}

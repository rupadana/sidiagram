import { Link, router, usePage } from '@inertiajs/react';
import { KeyRound, LayoutGrid, LogOut, Menu, Moon, Sun, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';

import { Avatar, IconButton, Wordmark } from '../components/ui';
import type { SharedProps } from '../types';

export function useTheme() {
    const [dark, setDark] = useState(
        () => typeof document !== 'undefined' && document.documentElement.classList.contains('dark'),
    );

    const toggle = () => {
        const next = !dark;
        document.documentElement.classList.toggle('dark', next);
        localStorage.theme = next ? 'dark' : 'light';
        setDark(next);
    };

    return { dark, toggle };
}

export function ThemeToggle() {
    const { dark, toggle } = useTheme();

    return (
        <IconButton onClick={toggle} label={dark ? 'Switch to light theme' : 'Switch to dark theme'}>
            {dark ? <Sun className="size-4" /> : <Moon className="size-4" />}
        </IconButton>
    );
}

export function Toast() {
    const { toast } = usePage().flash;
    const [visible, setVisible] = useState(false);

    useEffect(() => {
        if (typeof toast !== 'string') return;
        setVisible(true);
        const timer = setTimeout(() => setVisible(false), 3000);
        return () => clearTimeout(timer);
    }, [toast]);

    if (!visible || typeof toast !== 'string') return null;

    return (
        <div
            role="status"
            className="fixed right-4 bottom-4 z-50 rounded-xl bg-zinc-900 px-4 py-2.5 text-sm text-white shadow-lg dark:bg-white dark:text-zinc-900"
        >
            {toast}
        </div>
    );
}

export default function AppLayout({ children, sidebar }: { children: ReactNode; sidebar?: ReactNode }) {
    const { auth, name } = usePage<SharedProps>().props;
    const url = usePage().url;
    const [open, setOpen] = useState(false);

    useEffect(() => setOpen(false), [url]);

    const nav = [
        { href: '/', label: 'Diagrams', icon: LayoutGrid },
        { href: '/settings/tokens', label: 'API tokens', icon: KeyRound },
    ];

    return (
        <div className="flex h-full flex-col md:flex-row">
            <header className="flex items-center justify-between border-b border-zinc-200 px-4 py-2 md:hidden dark:border-zinc-800">
                <Link href="/" aria-label={`${name} home`}>
                    <Wordmark name={name} />
                </Link>
                <IconButton
                    onClick={() => setOpen(!open)}
                    label={open ? 'Close menu' : 'Open menu'}
                    aria-expanded={open}
                    aria-controls="app-sidebar"
                >
                    {open ? <X className="size-5" /> : <Menu className="size-5" />}
                </IconButton>
            </header>

            <aside
                id="app-sidebar"
                className={`${open ? 'flex' : 'hidden'} min-h-0 flex-1 flex-col bg-zinc-50 md:flex md:w-64 md:flex-none md:shrink-0 md:border-r md:border-zinc-200 dark:bg-zinc-900 md:dark:border-zinc-800`}
            >
                <Link href="/" className="hidden px-5 py-4 md:block" aria-label={`${name} home`}>
                    <Wordmark name={name} />
                </Link>

                <nav className="flex flex-col gap-0.5 px-3">
                    {nav.map(({ href, label, icon: Icon }) => (
                        <Link
                            key={href}
                            href={href}
                            aria-current={url === href ? 'page' : undefined}
                            className={`flex min-h-11 items-center gap-2.5 rounded-lg px-3 py-2 text-sm md:min-h-0 ${
                                url === href
                                    ? 'bg-white font-medium text-zinc-900 ring-1 ring-zinc-300 dark:bg-zinc-800 dark:text-white dark:ring-zinc-700'
                                    : 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-800/60'
                            }`}
                        >
                            <Icon className="size-4" />
                            {label}
                        </Link>
                    ))}
                </nav>

                <div className="mt-4 flex-1 overflow-y-auto px-3">{sidebar}</div>

                {auth.user && (
                    <div className="flex items-center gap-2 border-t border-zinc-200 px-4 py-3 dark:border-zinc-800">
                        <Avatar name={auth.user.name} />
                        <div className="min-w-0 flex-1">
                            <p className="truncate text-sm font-medium">{auth.user.name}</p>
                            <p className="truncate text-xs text-zinc-600 dark:text-zinc-400">{auth.user.email}</p>
                        </div>
                        <ThemeToggle />
                        <IconButton onClick={() => router.post('/logout')} label="Log out">
                            <LogOut className="size-4" />
                        </IconButton>
                    </div>
                )}
            </aside>

            <main className={`${open ? 'hidden' : ''} min-h-0 min-w-0 flex-1 overflow-y-auto md:block`}>
                {children}
            </main>
            <Toast />
        </div>
    );
}

import { Form, Link, router, usePage } from '@inertiajs/react';
import {
    Check,
    ChevronsUpDown,
    Compass,
    FolderPlus,
    KeyRound,
    LayoutGrid,
    LogOut,
    Menu,
    Moon,
    PenTool,
    Sun,
    UserRound,
    Users,
    X,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { useEffect, useRef, useState } from 'react';

import { Avatar, Button, Field, IconButton, Input, Modal, Wordmark } from '../components/ui';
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
        { href: '/', label: 'Discover', icon: Compass },
        { href: '/diagrams', label: 'Diagrams', icon: LayoutGrid },
        { href: '/drawings', label: 'Drawings', icon: PenTool },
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

                <div className="px-3 pb-3">
                    <WorkspaceSwitcher />
                </div>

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
                    <div className="border-t border-zinc-200 p-3 dark:border-zinc-800">
                        <ProfileMenu user={auth.user} />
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

/** Closes a popover on Escape or a press outside it, and returns focus to its trigger on Escape. */
function usePopover() {
    const [open, setOpen] = useState(false);
    const root = useRef<HTMLDivElement>(null);
    const trigger = useRef<HTMLButtonElement>(null);
    const url = usePage().url;

    useEffect(() => setOpen(false), [url]);
    useEffect(() => {
        if (!open) return;
        const press = (e: PointerEvent) => !root.current?.contains(e.target as Node) && setOpen(false);
        const key = (e: KeyboardEvent) => {
            if (e.key !== 'Escape') return;
            setOpen(false);
            trigger.current?.focus();
        };
        document.addEventListener('pointerdown', press);
        document.addEventListener('keydown', key);
        return () => {
            document.removeEventListener('pointerdown', press);
            document.removeEventListener('keydown', key);
        };
    }, [open]);

    return { open, setOpen, root, trigger };
}

const menuItem =
    'flex min-h-10 w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm text-zinc-700 hover:bg-zinc-100 focus-visible:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800 dark:focus-visible:bg-zinc-800';
const menuPanel =
    'absolute z-40 flex w-full min-w-56 flex-col gap-0.5 rounded-xl bg-white p-1.5 shadow-lg ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-700';
const divider = 'my-1 h-px bg-zinc-200 dark:bg-zinc-800';

function WorkspaceSwitcher() {
    const workspaces = usePage<SharedProps>().props.switcher;
    const { open, setOpen, root, trigger } = usePopover();
    const [creating, setCreating] = useState(false);
    const current = workspaces?.current;

    return (
        <div ref={root} className="relative">
            <button
                ref={trigger}
                type="button"
                onClick={() => setOpen(!open)}
                aria-expanded={open}
                aria-haspopup="menu"
                className="flex w-full items-center gap-2.5 rounded-lg bg-white px-2.5 py-2 text-left ring-1 ring-zinc-300 hover:bg-zinc-50 dark:bg-zinc-800 dark:ring-zinc-700 dark:hover:bg-zinc-700/60"
            >
                <span
                    aria-hidden="true"
                    className="flex size-7 shrink-0 items-center justify-center rounded-md bg-teal-700 text-xs font-semibold text-white"
                >
                    {current?.name.slice(0, 1).toUpperCase() ?? '?'}
                </span>
                <span className="min-w-0 flex-1">
                    <span className="block text-xs text-zinc-600 dark:text-zinc-400">Workspace</span>
                    <span className="block truncate text-sm font-medium">{current?.name ?? 'No workspace yet'}</span>
                </span>
                <ChevronsUpDown aria-hidden="true" className="size-4 shrink-0 text-zinc-500" />
            </button>

            {open && (
                <div role="menu" className={`${menuPanel} top-full mt-1.5`}>
                    {workspaces?.all.map((workspace) => (
                        <button
                            key={workspace.id}
                            type="button"
                            role="menuitemradio"
                            aria-checked={workspace.id === current?.id}
                            onClick={() => router.put('/current-workspace', { workspace_id: workspace.id })}
                            className={menuItem}
                        >
                            <span className="min-w-0 flex-1 truncate">{workspace.name}</span>
                            {workspace.id === current?.id && (
                                <Check aria-hidden="true" className="size-4 text-teal-700 dark:text-teal-400" />
                            )}
                        </button>
                    ))}
                    <div className={divider} />
                    {current && (
                        <Link href={`/workspaces/${current.id}/members`} role="menuitem" className={menuItem}>
                            <Users aria-hidden="true" className="size-4" /> Members and access
                        </Link>
                    )}
                    <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                            setOpen(false);
                            setCreating(true);
                        }}
                        className={menuItem}
                    >
                        <FolderPlus aria-hidden="true" className="size-4" /> New workspace
                    </button>
                </div>
            )}

            <Modal open={creating} onClose={() => setCreating(false)} title="New workspace">
                <Form
                    action="/workspaces"
                    method="post"
                    onSuccess={() => setCreating(false)}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Name" error={errors.name}>
                                <Input name="name" placeholder="e.g. Platform team" required autoFocus />
                            </Field>
                            <Button disabled={processing}>
                                <FolderPlus className="size-4" /> Create workspace
                            </Button>
                        </>
                    )}
                </Form>
            </Modal>
        </div>
    );
}

function ProfileMenu({ user }: { user: { name: string; email: string } }) {
    const { open, setOpen, root, trigger } = usePopover();
    const { dark, toggle } = useTheme();

    return (
        <div ref={root} className="relative">
            {open && (
                <div role="menu" className={`${menuPanel} bottom-full mb-1.5`}>
                    <Link href="/settings/profile" role="menuitem" className={menuItem}>
                        <UserRound aria-hidden="true" className="size-4" /> Profile settings
                    </Link>
                    <Link href="/settings/tokens" role="menuitem" className={menuItem}>
                        <KeyRound aria-hidden="true" className="size-4" /> API tokens
                    </Link>
                    <button type="button" role="menuitem" onClick={toggle} className={menuItem}>
                        {dark ? (
                            <Sun aria-hidden="true" className="size-4" />
                        ) : (
                            <Moon aria-hidden="true" className="size-4" />
                        )}
                        {dark ? 'Light theme' : 'Dark theme'}
                    </button>
                    <div className={divider} />
                    <button type="button" role="menuitem" onClick={() => router.post('/logout')} className={menuItem}>
                        <LogOut aria-hidden="true" className="size-4" /> Log out
                    </button>
                </div>
            )}
            <button
                ref={trigger}
                type="button"
                onClick={() => setOpen(!open)}
                aria-expanded={open}
                aria-haspopup="menu"
                className="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800/60"
            >
                <Avatar name={user.name} />
                <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium">{user.name}</span>
                    <span className="block truncate text-xs text-zinc-600 dark:text-zinc-400">{user.email}</span>
                </span>
                <ChevronsUpDown aria-hidden="true" className="size-4 shrink-0 text-zinc-500" />
            </button>
        </div>
    );
}

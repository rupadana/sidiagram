import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Wordmark } from '../components/ui';
import type { SharedProps } from '../types';

export default function AuthLayout({
    title,
    subtitle,
    children,
}: {
    title: string;
    subtitle: string;
    children: ReactNode;
}) {
    const { name } = usePage<SharedProps>().props;

    return (
        <main className="flex min-h-full items-center justify-center px-4 py-12">
            <div className="w-full max-w-sm">
                <div className="mb-8 flex flex-col items-center gap-3 text-center">
                    <Wordmark name={name} />
                    <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">{subtitle}</p>
                </div>
                <div className="rounded-2xl bg-white p-6 ring-1 ring-zinc-200 dark:bg-zinc-900 dark:ring-zinc-800">
                    {children}
                </div>
            </div>
        </main>
    );
}

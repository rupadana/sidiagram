import { Form, Head, router, usePage } from '@inertiajs/react';
import { Check, Copy, KeyRound, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Button, Field, IconButton, Input, Select } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import type { SectionAccess } from '../../types';

interface Token {
    id: number;
    name: string;
    last_used_at: string | null;
    created_at: string;
    diagrams_access: SectionAccess;
    drawings_access: SectionAccess;
}

const levels: { value: SectionAccess; label: string }[] = [
    { value: 'none', label: 'No access' },
    { value: 'view', label: 'Read-only' },
    { value: 'edit', label: 'Read and write' },
];

// What each level unlocks, mirroring the MCP server's tool scopes.
const sections = [
    {
        key: 'diagrams_access' as const,
        label: 'Diagrams',
        tools: {
            view: 'list_diagrams, get_diagram',
            edit: 'create_diagram, edit_dbml, replace_dbml, set_table_positions, arrange_tables, add_canvas_items, update_canvas_items, delete_canvas_items',
        },
    },
    {
        key: 'drawings_access' as const,
        label: 'Drawings',
        tools: {
            view: 'list_drawings, get_drawing',
            edit: 'create_drawing, add_drawing_elements, update_drawing_elements, delete_drawing_elements',
        },
    },
];

interface Props {
    tokens: Token[];
    mcpUrl: string;
}

export default function Tokens({ tokens, mcpUrl }: Props) {
    const { token } = usePage().flash;
    const plain = typeof token === 'string' ? token : null;
    const command = `claude mcp add --transport http sidiagram ${mcpUrl} --header "Authorization: Bearer ${plain ?? '<token>'}"`;

    return (
        <AppLayout>
            <Head title="API tokens" />
            <div className="mx-auto flex max-w-3xl flex-col gap-8 px-8 py-8">
                <div>
                    <h1 className="text-xl font-semibold tracking-tight">API tokens & MCP</h1>
                    <p className="text-sm text-zinc-600 dark:text-zinc-400">
                        Tokens let AI assistants use your diagrams and drawings through the MCP server. Each token gets
                        only the permissions you pick here, and never more than your own access.
                    </p>
                </div>

                <Form action="/settings/tokens" method="post" resetOnSuccess className="flex flex-col gap-4">
                    {({ errors, processing }) => (
                        <>
                            <Field label="Token name" error={errors.name}>
                                <Input name="name" placeholder="e.g. Claude Code laptop" required />
                            </Field>
                            <fieldset className="flex flex-col gap-3">
                                <legend className="mb-1 text-sm font-medium">Permissions</legend>
                                {sections.map((section) => (
                                    <PermissionRow key={section.key} section={section}>
                                        <Select
                                            name={section.key}
                                            defaultValue="view"
                                            aria-label={`${section.label} access`}
                                            className="w-48"
                                        >
                                            {levels.map((level) => (
                                                <option key={level.value} value={level.value}>
                                                    {level.label}
                                                </option>
                                            ))}
                                        </Select>
                                    </PermissionRow>
                                ))}
                                {errors.diagrams_access && (
                                    <p className="text-sm text-red-700 dark:text-red-400">{errors.diagrams_access}</p>
                                )}
                            </fieldset>
                            <Button disabled={processing} className="self-start">
                                <KeyRound className="size-4" /> Create token
                            </Button>
                        </>
                    )}
                </Form>

                {plain && (
                    <div className="rounded-2xl bg-emerald-50 p-4 ring-1 ring-emerald-200 dark:bg-emerald-950/40 dark:ring-emerald-900">
                        <p className="text-sm font-medium text-emerald-800 dark:text-emerald-300">
                            Copy your token now. You won't see it again.
                        </p>
                        <CopyLine value={plain} />
                    </div>
                )}

                <div className="flex flex-col gap-2">
                    <h2 className="text-sm font-semibold">Connect Claude Code</h2>
                    <CopyLine value={command} />
                    <p className="text-xs text-zinc-600 dark:text-zinc-400">
                        The assistant only sees the tools its token's permissions allow.
                    </p>
                </div>

                <ul className="divide-y divide-zinc-200 rounded-2xl ring-1 ring-zinc-200 dark:divide-zinc-800 dark:ring-zinc-800">
                    {tokens.length === 0 && (
                        <li className="px-4 py-6 text-sm text-zinc-600 dark:text-zinc-400">
                            No tokens yet. Create one above, then paste the command into a terminal to connect Claude
                            Code.
                        </li>
                    )}
                    {tokens.map((item) => (
                        <li key={item.id} className="flex flex-col gap-3 px-4 py-3">
                            <div className="flex items-center gap-3">
                                <KeyRound aria-hidden="true" className="size-4 text-zinc-600 dark:text-zinc-400" />
                                <div className="min-w-40 flex-1">
                                    <p className="text-sm font-medium">{item.name}</p>
                                    <p className="text-xs text-zinc-600 dark:text-zinc-400">
                                        {item.last_used_at
                                            ? `Last used ${new Date(item.last_used_at).toLocaleString()}`
                                            : 'Never used'}
                                    </p>
                                </div>
                                <IconButton
                                    onClick={() =>
                                        router.delete(`/settings/tokens/${item.id}`, { preserveScroll: true })
                                    }
                                    label={`Revoke ${item.name}`}
                                    className="hover:bg-red-50 hover:text-red-700 dark:hover:bg-red-950 dark:hover:text-red-400"
                                >
                                    <Trash2 className="size-4" />
                                </IconButton>
                            </div>
                            <div className="flex flex-wrap gap-2 pl-7">
                                {sections.map((section) => (
                                    <Select
                                        key={section.key}
                                        value={item[section.key]}
                                        onChange={(e) =>
                                            router.put(
                                                `/settings/tokens/${item.id}`,
                                                {
                                                    diagrams_access: item.diagrams_access,
                                                    drawings_access: item.drawings_access,
                                                    [section.key]: e.target.value,
                                                },
                                                { preserveScroll: true },
                                            )
                                        }
                                        aria-label={`${section.label} access for ${item.name}`}
                                        title={section.label}
                                        className="w-56"
                                    >
                                        {levels.map((level) => (
                                            <option key={level.value} value={level.value}>
                                                {section.label}: {level.label}
                                            </option>
                                        ))}
                                    </Select>
                                ))}
                            </div>
                        </li>
                    ))}
                </ul>
            </div>
        </AppLayout>
    );
}

function CopyLine({ value }: { value: string }) {
    const [copied, setCopied] = useState(false);

    return (
        <div className="mt-2 flex items-center gap-2 rounded-lg bg-zinc-900 px-3 py-2 font-mono text-xs text-zinc-100">
            <code className="flex-1 overflow-x-auto whitespace-nowrap">{value}</code>
            <button
                onClick={() => {
                    void navigator.clipboard.writeText(value);
                    setCopied(true);
                    setTimeout(() => setCopied(false), 1500);
                }}
                className="inline-flex size-11 shrink-0 items-center justify-center rounded text-zinc-300 hover:bg-zinc-800 hover:text-white md:size-8"
                aria-label={copied ? 'Copied' : 'Copy command'}
            >
                {copied ? (
                    <Check aria-hidden="true" className="size-4" />
                ) : (
                    <Copy aria-hidden="true" className="size-4" />
                )}
            </button>
        </div>
    );
}

function PermissionRow({ section, children }: { section: (typeof sections)[number]; children: React.ReactNode }) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg px-3 py-2.5 ring-1 ring-zinc-200 dark:ring-zinc-800">
            <div className="min-w-0 flex-1">
                <p className="text-sm font-medium">{section.label}</p>
                <p className="text-xs text-zinc-600 dark:text-zinc-400">
                    Read-only: {section.tools.view}. Read and write adds {section.tools.edit}.
                </p>
            </div>
            {children}
        </div>
    );
}

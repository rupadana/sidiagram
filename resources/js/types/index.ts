export type Role = 'viewer' | 'editor' | 'admin' | 'owner';

export interface User {
    id: number;
    name: string;
    email: string;
}

/** What a diagram is written in: DBML (the default, a database diagram) or Mermaid. */
export type DiagramKind = 'dbml' | 'mermaid';

export interface DiagramSummary {
    id: number;
    name: string;
    kind: DiagramKind;
    workspace_id: number;
    updated_at: string;
}

export type DrawingSummary = Omit<DiagramSummary, 'kind'>;

export type SectionAccess = 'none' | 'view' | 'edit';

export interface Member {
    id: number;
    role: Role;
    user: User;
}

export interface WorkspaceMember extends Member {
    diagrams_access: SectionAccess;
    drawings_access: SectionAccess;
}

export interface ReverbClient {
    key: string | null;
    host: string | null;
    port: number | null;
    scheme: string | null;
}

export interface WorkspaceRef {
    id: number;
    name: string;
}

export interface SharedProps {
    name: string;
    auth: { user: User | null };
    switcher: { all: WorkspaceRef[]; current: (WorkspaceRef & { role: Role }) | null } | null;
    reverb: ReverbClient;
    [key: string]: unknown;
}

export const roles: Role[] = ['viewer', 'editor', 'admin', 'owner'];

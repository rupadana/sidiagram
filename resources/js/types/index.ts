export type Role = 'viewer' | 'editor' | 'admin' | 'owner';

export interface User {
    id: number;
    name: string;
    email: string;
}

export interface DiagramSummary {
    id: number;
    name: string;
    workspace_id: number;
    updated_at: string;
}

export interface Member {
    id: number;
    role: Role;
    user: User;
}

export interface ReverbClient {
    key: string | null;
    host: string | null;
    port: number | null;
    scheme: string | null;
}

export interface SharedProps {
    name: string;
    auth: { user: User | null };
    reverb: ReverbClient;
    [key: string]: unknown;
}

export const roles: Role[] = ['viewer', 'editor', 'admin', 'owner'];

use laravel::auth::{Access, policy};
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Role, User};

#[model]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    pub owner_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Workspace {
    pub async fn create_for(owner: &User, name: &str) -> laravel::Result<Self> {
        let workspace = create!(Workspace {
            name,
            owner_id: owner.id
        })
        .await?;

        create!(WorkspaceMember {
            workspace_id: workspace.id,
            user_id: owner.id,
            role: Role::Owner,
        })
        .await?;

        Ok(workspace)
    }

    pub async fn role_of(&self, user: &User) -> laravel::Result<Option<Role>> {
        WorkspaceMember::query()
            .filter(WorkspaceMember::workspace_id.eq(self.id) & WorkspaceMember::user_id.eq(user.id))
            .value(WorkspaceMember::role)
            .await
    }
}

#[model]
pub struct WorkspaceMember {
    pub id: u64,
    pub workspace_id: u64,
    pub user_id: u64,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct WorkspacePolicy;

#[policy]
impl WorkspacePolicy {
    pub async fn view(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Viewer).await
    }

    pub async fn create_diagram(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Editor).await
    }

    pub async fn update(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Admin).await
    }

    pub async fn manage_members(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Admin).await
    }

    pub async fn delete(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Owner).await
    }
}

impl WorkspacePolicy {
    async fn at_least(user: &User, workspace: &Workspace, needed: Role) -> laravel::Result<Access> {
        Ok(access(workspace.role_of(user).await?, needed))
    }
}

/// Non-members get a 404 so workspaces and diagrams don't leak; members lacking the role get a 403...
pub fn access(role: Option<Role>, needed: Role) -> Access {
    match role {
        None => Access::deny_as_not_found(),
        Some(role) if role >= needed => Access::allow(),
        Some(_) => Access::deny("Your role does not allow this action."),
    }
}

use laravel::auth::{Access, policy};
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Role, Section, SectionAccess, User};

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
            diagrams_access: SectionAccess::Edit,
            drawings_access: SectionAccess::Edit,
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

    /// The workspace the user is working in: the one they last picked, else the first they joined.
    pub async fn current_for(user: &User) -> laravel::Result<Option<(Workspace, WorkspaceMember)>> {
        let memberships = WorkspaceMember::query()
            .filter(WorkspaceMember::user_id.eq(user.id))
            .order_by(WorkspaceMember::id)
            .get()
            .await?;
        let Some(member) = memberships
            .iter()
            .find(|m| Some(m.workspace_id) == user.current_workspace_id)
            .or(memberships.first())
        else {
            return Ok(None);
        };

        Ok(Some((
            Workspace::find_or_fail(member.workspace_id).await?,
            member.clone(),
        )))
    }

    /// The user's role inside one section, or `None` when they are not a member or the section is hidden from them.
    pub async fn section_role(workspace_id: u64, user: &User, section: Section) -> laravel::Result<Option<Role>> {
        let member = WorkspaceMember::query()
            .filter(WorkspaceMember::workspace_id.eq(workspace_id) & WorkspaceMember::user_id.eq(user.id))
            .first()
            .await?;

        Ok(member.and_then(|m| m.role_in(section)))
    }
}

#[model]
pub struct WorkspaceMember {
    pub id: u64,
    pub workspace_id: u64,
    pub user_id: u64,
    pub role: Role,
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WorkspaceMember {
    /// Admins and owners keep their role everywhere; other members get what their access in that section allows.
    pub fn role_in(&self, section: Section) -> Option<Role> {
        if self.role >= Role::Admin {
            return Some(self.role);
        }

        let access = match section {
            Section::Diagrams => self.diagrams_access,
            Section::Drawings => self.drawings_access,
        };

        match access {
            SectionAccess::None => None,
            SectionAccess::View => Some(Role::Viewer),
            SectionAccess::Edit => Some(Role::Editor),
        }
    }
}

pub struct WorkspacePolicy;

#[policy]
impl WorkspacePolicy {
    pub async fn view(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        Self::at_least(user, workspace, Role::Viewer).await
    }

    pub async fn create_diagram(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        let role = Workspace::section_role(workspace.id, user, Section::Diagrams).await?;
        member_access(workspace, user, role, Role::Editor).await
    }

    pub async fn create_drawing(user: &User, workspace: &Workspace) -> laravel::Result<Access> {
        let role = Workspace::section_role(workspace.id, user, Section::Drawings).await?;
        member_access(workspace, user, role, Role::Editor).await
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

/// A member whose section is hidden gets a 403 rather than the non-member 404: they can see the workspace exists.
async fn member_access(
    workspace: &Workspace,
    user: &User,
    role: Option<Role>,
    needed: Role,
) -> laravel::Result<Access> {
    if role.is_none() && workspace.role_of(user).await?.is_some() {
        return Ok(Access::deny("You don't have access to this section."));
    }

    Ok(access(role, needed))
}

/// Non-members get a 404 so workspaces and diagrams don't leak; members lacking the role get a 403...
pub fn access(role: Option<Role>, needed: Role) -> Access {
    match role {
        None => Access::deny_as_not_found(),
        Some(role) if role >= needed => Access::allow(),
        Some(_) => Access::deny("Your role does not allow this action."),
    }
}

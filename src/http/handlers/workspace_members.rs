use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{Role, SectionAccess, User, Workspace, WorkspaceMember, WorkspacePolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMember {
    #[transform(lowercase)]
    #[validate(required, email, exists(User::email))]
    pub email: String,
    pub role: Role,
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MemberAccess {
    pub role: Role,
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
}

pub async fn index(user: Authenticated<User>, workspace: Workspace) -> laravel::Result<Page> {
    user.authorize(WorkspacePolicy::view, &workspace).await?;

    let members = WorkspaceMember::query()
        .filter(WorkspaceMember::workspace_id.eq(workspace.id))
        .get()
        .await?;

    let users = User::find_many(members.iter().map(|m| m.user_id).collect::<Vec<_>>()).await?;

    let members: Vec<_> = members
        .iter()
        .filter_map(|member| {
            let person = users.iter().find(|u| u.id == member.user_id)?;
            Some(json!({
                "id": member.id,
                "role": member.role,
                "diagrams_access": member.diagrams_access,
                "drawings_access": member.drawings_access,
                "user": person,
            }))
        })
        .collect();

    let can_manage = user.can(WorkspacePolicy::manage_members, &workspace).await?;
    let can_delete = user.can(WorkspacePolicy::delete, &workspace).await?;

    Ok(inertia::render(
        "Workspaces/Members",
        props! { workspace, members, "canManage" => can_manage, "canDelete" => can_delete },
    ))
}

pub async fn store(
    user: Authenticated<User>,
    workspace: Workspace,
    Valid(form): Valid<NewMember>,
) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::manage_members, &workspace).await?;
    guard_owner_role(&user, &workspace, form.role).await?;

    let invitee = User::first_where(User::email.eq(&form.email)).await?.or_abort(404)?;

    if workspace.role_of(&invitee).await?.is_some() {
        invalid!(email => "This user is already a member.");
    }

    create!(WorkspaceMember {
        workspace_id: workspace.id,
        user_id: invitee.id,
        role: form.role,
        diagrams_access: form.diagrams_access,
        drawings_access: form.drawings_access,
    })
    .await?;

    inertia::flash("toast", "Member added.")?;

    Ok(Redirect::back())
}

pub async fn update(
    user: Authenticated<User>,
    workspace: Workspace,
    Params((_, member_id)): Params<(u64, u64)>,
    Valid(form): Valid<MemberAccess>,
) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::manage_members, &workspace).await?;
    guard_owner_role(&user, &workspace, form.role).await?;

    let mut member = find_member(&workspace, member_id).await?;
    guard_owner_role(&user, &workspace, member.role).await?;

    update!(member {
        role: form.role,
        diagrams_access: form.diagrams_access,
        drawings_access: form.drawings_access,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    user: Authenticated<User>,
    workspace: Workspace,
    Params((_, member_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    let member = find_member(&workspace, member_id).await?;

    if member.user_id != user.id {
        user.authorize(WorkspacePolicy::manage_members, &workspace).await?;
        guard_owner_role(&user, &workspace, member.role).await?;
    }

    if member.role == Role::Owner {
        laravel::abort_unless(owner_count(&workspace).await? > 1, 422)?;
    }

    member.delete().await?;

    Ok(Redirect::back())
}

async fn find_member(workspace: &Workspace, id: u64) -> laravel::Result<WorkspaceMember> {
    WorkspaceMember::query()
        .filter(WorkspaceMember::id.eq(id) & WorkspaceMember::workspace_id.eq(workspace.id))
        .first_or_fail()
        .await
}

/// Only owners may grant, change, or remove the owner role...
async fn guard_owner_role(user: &User, workspace: &Workspace, role: Role) -> laravel::Result<()> {
    if role == Role::Owner && workspace.role_of(user).await? != Some(Role::Owner) {
        return Err(laravel::abort_with(403, "Only owners can manage owners."));
    }

    Ok(())
}

async fn owner_count(workspace: &Workspace) -> laravel::Result<usize> {
    let owners = WorkspaceMember::query()
        .filter(WorkspaceMember::workspace_id.eq(workspace.id) & WorkspaceMember::role.eq(Role::Owner))
        .pluck(WorkspaceMember::id)
        .await?;

    Ok(owners.len())
}

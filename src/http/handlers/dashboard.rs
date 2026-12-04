use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Diagram, Role, User, Workspace, WorkspaceMember};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let memberships = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .get()
        .await?;

    let workspaces = Workspace::query()
        .filter(Workspace::id.is_in(memberships.iter().map(|m| m.workspace_id).collect::<Vec<_>>()))
        .order_by(Workspace::name)
        .get()
        .await?;

    let diagrams = Diagram::visible_to(&user).await?;

    let workspaces: Vec<_> = workspaces
        .iter()
        .map(|workspace| {
            let role = memberships
                .iter()
                .find(|m| m.workspace_id == workspace.id)
                .map(|m| m.role)
                .unwrap_or(Role::Viewer);

            json!({
                "id": workspace.id,
                "name": workspace.name,
                "role": role,
                "diagrams": diagrams.iter().filter(|d| d.workspace_id == workspace.id).collect::<Vec<_>>(),
            })
        })
        .collect();

    let shared: Vec<_> = diagrams
        .iter()
        .filter(|d| !memberships.iter().any(|m| m.workspace_id == d.workspace_id))
        .collect();

    Ok(inertia::render("Dashboard", props! { workspaces, shared }))
}

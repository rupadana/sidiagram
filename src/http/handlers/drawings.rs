use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{
    DocumentKind, DocumentVisit, Drawing, DrawingMember, DrawingPolicy, Role, Section, User, Workspace,
    WorkspaceMember, WorkspacePolicy,
};

#[laravel::input]
#[validate(authenticated)]
pub struct DrawingForm {
    #[validate(required, max_length(150))]
    pub name: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let memberships = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .get()
        .await?;
    // Only the active workspace, so the list matches the switcher in the sidebar.
    let current = Workspace::current_for(&user).await?.map(|(workspace, _)| workspace.id);
    let memberships: Vec<_> = memberships
        .into_iter()
        .filter(|m| Some(m.workspace_id) == current && m.role_in(Section::Drawings).is_some())
        .collect();
    let workspace_ids: Vec<_> = memberships.iter().map(|m| m.workspace_id).collect();

    let workspaces = Workspace::query()
        .filter(Workspace::id.is_in(workspace_ids.clone()))
        .order_by(Workspace::name)
        .get()
        .await?;

    let drawings = Drawing::query()
        .filter(Drawing::workspace_id.is_in(workspace_ids))
        .order_by(Drawing::updated_at.desc())
        .get()
        .await?;

    let workspaces: Vec<_> = workspaces
        .iter()
        .map(|workspace| {
            let role = memberships
                .iter()
                .find(|m| m.workspace_id == workspace.id)
                .and_then(|m| m.role_in(Section::Drawings))
                .unwrap_or(Role::Viewer);

            json!({
                "id": workspace.id,
                "name": workspace.name,
                "role": role,
                "drawings": drawings.iter().filter(|d| d.workspace_id == workspace.id).collect::<Vec<_>>(),
            })
        })
        .collect();

    Ok(inertia::render("Drawings/Index", props! { workspaces }))
}

pub async fn store(
    user: Authenticated<User>,
    workspace: Workspace,
    Valid(form): Valid<DrawingForm>,
) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::create_drawing, &workspace).await?;

    let drawing = Drawing::create_in(&workspace, &user, &form.name).await?;

    Ok(redirect!(show, &drawing))
}

pub async fn show(user: Authenticated<User>, drawing: Drawing) -> laravel::Result<Page> {
    user.authorize(DrawingPolicy::view, &drawing).await?;
    DocumentVisit::record(&user, DocumentKind::Drawing, drawing.id, drawing.workspace_id).await?;

    let can = json!({
        "update": user.can(DrawingPolicy::update, &drawing).await?,
        "share": user.can(DrawingPolicy::share, &drawing).await?,
        "delete": user.can(DrawingPolicy::delete, &drawing).await?,
    });
    let members = if can["share"] == true {
        members_of(&drawing).await?
    } else {
        vec![]
    };
    let workspace = Workspace::find_or_fail(drawing.workspace_id).await?;

    Ok(inertia::render(
        "Drawings/Show",
        props! {
            "drawing" => &drawing,
            "scene" => &drawing.scene,
            "workspace" => json!({ "id": workspace.id, "name": workspace.name }),
            can,
            members,
        },
    ))
}

pub async fn update(
    user: Authenticated<User>,
    mut drawing: Drawing,
    Valid(form): Valid<DrawingForm>,
) -> laravel::Result<Redirect> {
    user.authorize(DrawingPolicy::update, &drawing).await?;

    update!(drawing { name: form.name }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, drawing: Drawing) -> laravel::Result<Redirect> {
    user.authorize(DrawingPolicy::delete, &drawing).await?;

    drawing.delete().await?;

    inertia::flash("toast", "Drawing deleted.")?;

    Ok(redirect!(index))
}

async fn members_of(drawing: &Drawing) -> laravel::Result<Vec<serde_json::Value>> {
    let members = DrawingMember::query()
        .filter(DrawingMember::drawing_id.eq(drawing.id))
        .get()
        .await?;
    let users = User::find_many(members.iter().map(|m| m.user_id).collect::<Vec<_>>()).await?;

    Ok(members
        .iter()
        .filter_map(|member| {
            let person = users.iter().find(|u| u.id == member.user_id)?;
            Some(json!({ "id": member.id, "role": member.role, "user": person }))
        })
        .collect())
}

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{
    Diagram, DiagramKind, DiagramMember, DiagramPolicy, DocumentKind, DocumentVisit, Section, User, Workspace,
    WorkspacePolicy,
};

#[laravel::input]
#[validate(authenticated)]
pub struct DiagramForm {
    #[validate(required, max_length(150))]
    pub name: String,
    pub kind: Option<DiagramKind>,
}

/// The active workspace's diagrams. Documents shared from elsewhere live on Discover.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let visible = Diagram::visible_to(&user).await?;

    let workspace = match Workspace::current_for(&user).await? {
        Some((workspace, member)) => json!({
            "id": workspace.id,
            "name": workspace.name,
            "role": member.role_in(Section::Diagrams),
            "diagrams": visible.iter().filter(|d| d.workspace_id == workspace.id).collect::<Vec<_>>(),
        }),
        None => serde_json::Value::Null,
    };

    Ok(inertia::render("Diagrams/Index", props! { workspace }))
}

pub async fn store(
    user: Authenticated<User>,
    workspace: Workspace,
    Valid(form): Valid<DiagramForm>,
) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::create_diagram, &workspace).await?;

    let diagram = Diagram::create_in(&workspace, &user, &form.name, form.kind.unwrap_or_default()).await?;

    Ok(redirect!(show, &diagram))
}

pub async fn show(user: Authenticated<User>, diagram: Diagram) -> laravel::Result<Page> {
    user.authorize(DiagramPolicy::view, &diagram).await?;
    DocumentVisit::record(&user, DocumentKind::Diagram, diagram.id, diagram.workspace_id).await?;

    let can = json!({
        "update": user.can(DiagramPolicy::update, &diagram).await?,
        "share": user.can(DiagramPolicy::share, &diagram).await?,
        "delete": user.can(DiagramPolicy::delete, &diagram).await?,
    });

    let members = if can["share"] == true {
        members_of(&diagram).await?
    } else {
        vec![]
    };
    let workspace = Workspace::find_or_fail(diagram.workspace_id).await?;

    Ok(inertia::render(
        "Diagrams/Show",
        props! {
            "diagram" => &diagram,
            "state" => &diagram.state,
            "workspace" => json!({ "id": workspace.id, "name": workspace.name }),
            can,
            members,
        },
    ))
}

pub async fn update(
    user: Authenticated<User>,
    mut diagram: Diagram,
    Valid(form): Valid<DiagramForm>,
) -> laravel::Result<Redirect> {
    user.authorize(DiagramPolicy::update, &diagram).await?;

    update!(diagram { name: form.name }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, diagram: Diagram) -> laravel::Result<Redirect> {
    user.authorize(DiagramPolicy::delete, &diagram).await?;

    diagram.delete().await?;

    inertia::flash("toast", "Diagram deleted.")?;

    Ok(redirect!(index))
}

async fn members_of(diagram: &Diagram) -> laravel::Result<Vec<serde_json::Value>> {
    let members = DiagramMember::query()
        .filter(DiagramMember::diagram_id.eq(diagram.id))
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

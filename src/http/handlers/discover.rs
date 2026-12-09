use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::{
    Diagram, DiagramMember, DocumentKind, DocumentVisit, Drawing, DrawingMember, Section, User, Workspace,
};

const RECENT: usize = 24;

/// Home: the documents this user opened most recently in their active workspace, and documents shared with them.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let recent = recent(&user).await?;
    let shared = shared_with(&user).await?;

    Ok(inertia::render("Discover", props! { recent, shared }))
}

async fn recent(user: &User) -> laravel::Result<Vec<Value>> {
    let Some((workspace, member)) = Workspace::current_for(user).await? else {
        return Ok(vec![]);
    };

    let visits = DocumentVisit::query()
        .filter(DocumentVisit::user_id.eq(user.id) & DocumentVisit::workspace_id.eq(workspace.id))
        .order_by(DocumentVisit::opened_at.desc())
        .get()
        .await?;
    let ids = |kind| {
        visits
            .iter()
            .filter(|v| v.kind == kind)
            .map(|v| v.document_id)
            .collect::<Vec<_>>()
    };

    // Hidden sections stay hidden here too; deleted documents simply drop out.
    let diagrams = match member.role_in(Section::Diagrams) {
        Some(_) => Diagram::find_many(ids(DocumentKind::Diagram)).await?,
        None => vec![],
    };
    let drawings = match member.role_in(Section::Drawings) {
        Some(_) => Drawing::find_many(ids(DocumentKind::Drawing)).await?,
        None => vec![],
    };

    let recent: Vec<_> = visits
        .iter()
        .filter_map(|visit| {
            let (name, updated_at) = match visit.kind {
                DocumentKind::Diagram => diagrams
                    .iter()
                    .find(|d| d.id == visit.document_id && d.workspace_id == workspace.id)
                    .map(|d| (&d.name, d.updated_at))?,
                DocumentKind::Drawing => drawings
                    .iter()
                    .find(|d| d.id == visit.document_id && d.workspace_id == workspace.id)
                    .map(|d| (&d.name, d.updated_at))?,
            };

            Some(json!({
                "kind": visit.kind,
                "id": visit.document_id,
                "name": name,
                "opened_at": visit.opened_at,
                "updated_at": updated_at,
            }))
        })
        .take(RECENT)
        .collect();

    Ok(recent)
}

/// Every document someone invited this account to, from any workspace; documents the user created don't count.
async fn shared_with(user: &User) -> laravel::Result<Vec<Value>> {
    let diagram_ids = DiagramMember::query()
        .filter(DiagramMember::user_id.eq(user.id))
        .pluck(DiagramMember::diagram_id)
        .await?;
    let drawing_ids = DrawingMember::query()
        .filter(DrawingMember::user_id.eq(user.id))
        .pluck(DrawingMember::drawing_id)
        .await?;

    let diagrams = Diagram::find_many(diagram_ids).await?;
    let drawings = Drawing::find_many(drawing_ids).await?;

    let mut shared: Vec<(Timestamp, u64, Value)> = diagrams
        .iter()
        .filter(|d| d.created_by != user.id)
        .map(|d| {
            (
                d.updated_at,
                d.workspace_id,
                json!({ "kind": DocumentKind::Diagram, "id": d.id, "name": d.name, "updated_at": d.updated_at }),
            )
        })
        .chain(drawings.iter().filter(|d| d.created_by != user.id).map(|d| {
            (
                d.updated_at,
                d.workspace_id,
                json!({ "kind": DocumentKind::Drawing, "id": d.id, "name": d.name, "updated_at": d.updated_at }),
            )
        }))
        .collect();
    shared.sort_by_key(|item| std::cmp::Reverse(item.0));

    let workspaces = Workspace::find_many(shared.iter().map(|(_, w, _)| *w).collect::<Vec<_>>()).await?;

    Ok(shared
        .into_iter()
        .map(|(_, workspace_id, mut item)| {
            item["workspace"] = json!(workspaces.iter().find(|w| w.id == workspace_id).map(|w| &w.name));
            item
        })
        .collect())
}

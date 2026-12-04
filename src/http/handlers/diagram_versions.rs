use std::collections::HashMap;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Diagram, DiagramPolicy, DiagramVersion, User};

pub async fn index(user: Authenticated<User>, diagram: Diagram) -> laravel::Result<Json<Value>> {
    user.authorize(DiagramPolicy::view, &diagram).await?;

    let versions = DiagramVersion::query()
        .filter(DiagramVersion::diagram_id.eq(diagram.id))
        .order_by(DiagramVersion::id.desc())
        .get()
        .await?;

    let user_ids: Vec<u64> = versions.iter().filter_map(|version| version.user_id).collect();
    let names: HashMap<u64, String> = User::query()
        .filter(User::id.is_in(user_ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect();

    let versions: Vec<Value> = versions
        .into_iter()
        .map(|version| {
            json!({
                "id": version.id,
                "reason": version.reason,
                "user": version.user_id.and_then(|id| names.get(&id)),
                "created_at": version.created_at,
            })
        })
        .collect();

    Ok(Json(json!({ "versions": versions })))
}

pub async fn show(
    user: Authenticated<User>,
    diagram: Diagram,
    Params((_, version_id)): Params<(u64, u64)>,
) -> laravel::Result<Json<Value>> {
    user.authorize(DiagramPolicy::view, &diagram).await?;

    let version = find(&diagram, version_id).await?;

    Ok(Json(json!({ "id": version.id, "dbml": version.dbml })))
}

pub async fn find(diagram: &Diagram, id: u64) -> laravel::Result<DiagramVersion> {
    DiagramVersion::query()
        .filter(DiagramVersion::id.eq(id) & DiagramVersion::diagram_id.eq(diagram.id))
        .first()
        .await?
        .or_abort(404)
}

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::http::handlers::diagram_versions;
use crate::models::{Diagram, DiagramPolicy, User, VersionReason};

/// Puts a saved version's content back, live for everyone; the content it replaces is kept as a version.
pub async fn store(
    user: Authenticated<User>,
    diagram: Diagram,
    Params((_, version_id)): Params<(u64, u64)>,
) -> laravel::Result<Json<Value>> {
    user.authorize(DiagramPolicy::update, &diagram).await?;

    let version = diagram_versions::find(&diagram, version_id).await?;
    let positions: Value = serde_json::from_str(&version.positions).unwrap_or_default();

    actions::diagrams::change(diagram.id, user.id, VersionReason::Restore, None, |doc| {
        Ok(((), Some(doc.restore(&version.dbml, &positions))))
    })
    .await?;

    Ok(Json(json!({ "ok": true })))
}

use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{Diagram, DiagramPolicy, User, VersionReason};
use crate::support::diagram_doc;

#[laravel::input]
#[validate(authorize(DiagramPolicy::update, route("diagram")))]
pub struct DocUpdate {
    #[validate(required)]
    pub update: String,
}

/// The full document state, for clients that missed broadcasts.
pub async fn show(user: Authenticated<User>, diagram: Diagram) -> laravel::Result<Json<Value>> {
    user.authorize(DiagramPolicy::view, &diagram).await?;

    Ok(Json(json!({ "state": diagram.state })))
}

/// Merges a client's Yjs update into the stored document and relays it to the other collaborators.
pub async fn update(
    user: Authenticated<User>,
    diagram: Diagram,
    form: ValidRequest<DocUpdate>,
) -> laravel::Result<Json<Value>> {
    let bytes = diagram_doc::decode(&form.update)?;
    let socket = form.request().header("X-Socket-ID").map(str::to_owned);

    actions::diagrams::change(diagram.id, user.id, VersionReason::Autosave, socket, |doc| {
        doc.apply(&bytes)?;
        Ok(((), Some(bytes.clone())))
    })
    .await?;

    Ok(Json(json!({ "ok": true })))
}

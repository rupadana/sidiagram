use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Diagram, DiagramPolicy, User};
use crate::support::preview;

#[laravel::input]
#[validate(authorize(DiagramPolicy::update, route("diagram")))]
pub struct PreviewUpdate {
    #[validate(required, base64, max_length(2_000_000))]
    pub preview: String,
}

pub async fn show(user: Authenticated<User>, diagram: Diagram) -> laravel::Result<Response> {
    user.authorize(DiagramPolicy::view, &diagram).await?;

    preview::response(diagram.preview)
}

/// Editors send a fresh thumbnail of the canvas a few seconds after they change it.
pub async fn update(mut diagram: Diagram, Valid(form): Valid<PreviewUpdate>) -> laravel::Result<Json<Value>> {
    if !preview::is_png(&form.preview) {
        return Err(laravel::abort_with(422, "The preview must be a PNG image."));
    }

    update!(diagram {
        preview: Some(form.preview)
    })
    .await?;

    Ok(Json(json!({ "updated_at": diagram.updated_at })))
}

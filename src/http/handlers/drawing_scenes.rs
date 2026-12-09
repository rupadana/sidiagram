use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{Drawing, DrawingPolicy, User};
use crate::support::preview;

/// The stored scene, for collaborators catching up on changes too large to whisper.
pub async fn show(user: Authenticated<User>, drawing: Drawing) -> laravel::Result<Json<Value>> {
    user.authorize(DrawingPolicy::view, &drawing).await?;

    Ok(Json(json!({ "scene": drawing.scene })))
}

#[laravel::input]
#[validate(authorize(DrawingPolicy::update, route("drawing")))]
pub struct SceneUpdate {
    #[validate(required, json)]
    pub scene: String,
    /// Empty clears the preview, for a canvas with nothing left on it.
    #[validate(base64, max_length(2_000_000))]
    pub preview: Option<String>,
}

pub async fn update(
    user: Authenticated<User>,
    drawing: Drawing,
    Valid(form): Valid<SceneUpdate>,
) -> laravel::Result<Json<Value>> {
    let mut drawing = actions::drawings::save(drawing.id, user.id, &form.scene).await?;

    if let Some(preview) = form.preview {
        let preview = Some(preview).filter(|p| !p.is_empty());
        if preview.as_deref().is_some_and(|p| !preview::is_png(p)) {
            return Err(laravel::abort_with(422, "The preview must be a PNG image."));
        }
        update!(drawing { preview }).await?;
    }

    Ok(Json(json!({ "updated_at": drawing.updated_at })))
}

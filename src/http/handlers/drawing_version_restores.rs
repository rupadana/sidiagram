use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::http::handlers::drawing_versions;
use crate::models::{Drawing, DrawingPolicy, User};

/// Puts a saved version's scene back; the scene it replaces is kept as a version.
pub async fn store(
    user: Authenticated<User>,
    drawing: Drawing,
    Params((_, version_id)): Params<(u64, u64)>,
) -> laravel::Result<Json<Value>> {
    user.authorize(DrawingPolicy::update, &drawing).await?;

    let version = drawing_versions::find(&drawing, version_id).await?;
    let drawing = actions::drawings::restore(drawing.id, user.id, &version.scene).await?;

    Ok(Json(json!({ "scene": drawing.scene })))
}

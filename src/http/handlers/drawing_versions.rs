use std::collections::HashMap;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Drawing, DrawingPolicy, DrawingVersion, User};

pub async fn index(user: Authenticated<User>, drawing: Drawing) -> laravel::Result<Json<Value>> {
    user.authorize(DrawingPolicy::view, &drawing).await?;

    let versions = DrawingVersion::query()
        .filter(DrawingVersion::drawing_id.eq(drawing.id))
        .order_by(DrawingVersion::id.desc())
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
    drawing: Drawing,
    Params((_, version_id)): Params<(u64, u64)>,
) -> laravel::Result<Json<Value>> {
    user.authorize(DrawingPolicy::view, &drawing).await?;

    let version = find(&drawing, version_id).await?;

    Ok(Json(json!({ "id": version.id, "scene": version.scene })))
}

pub async fn find(drawing: &Drawing, id: u64) -> laravel::Result<DrawingVersion> {
    DrawingVersion::query()
        .filter(DrawingVersion::id.eq(id) & DrawingVersion::drawing_id.eq(drawing.id))
        .first()
        .await?
        .or_abort(404)
}

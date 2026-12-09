use laravel::broadcast;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Map, Value, json};
use tokio::sync::Mutex;

use crate::models::{Drawing, DrawingVersion, VersionReason};

// ponytail: one process-wide lock for every scene write, like diagrams; per-drawing locks if contention shows up.
static WRITE_LOCK: Mutex<()> = Mutex::const_new(());

/// Edits are grouped like a diagram's: a version is kept only when the last one is older than this.
const AUTOSAVE_EVERY_MINUTES: i64 = 5;

/// Merges an editor's scene into the stored one element by element, so collaborators saving at once lose nothing.
pub async fn save(drawing_id: u64, user_id: u64, scene: &str) -> laravel::Result<Drawing> {
    let _guard = WRITE_LOCK.lock().await;
    let drawing = Drawing::find_or_fail(drawing_id).await?;
    let merged = merge(&drawing.scene, scene)?;

    replace_scene(drawing, user_id, VersionReason::Autosave, merged).await
}

/// Runs an AI tool's change on the stored elements, saves it as its own version, and tells open editors to
/// catch up. The tool's error comes back as `Ok(Err(..))`, with nothing saved.
pub async fn edit<T>(
    drawing_id: u64,
    user_id: u64,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, String>,
) -> laravel::Result<Result<T, String>> {
    let _guard = WRITE_LOCK.lock().await;
    let drawing = Drawing::find_or_fail(drawing_id).await?;

    let mut scene = parse(&drawing.scene)?;
    let mut list = elements(&scene).to_vec();
    let outcome = match change(&mut list) {
        Ok(outcome) => outcome,
        Err(message) => return Ok(Err(message)),
    };
    scene["elements"] = Value::Array(list);

    replace_scene(drawing, user_id, VersionReason::AiEdit, scene.to_string()).await?;

    let sent = broadcast::presence(format!("drawing.{drawing_id}"))
        .send_now("scene.saved", json!({}))
        .await;
    // The edit is saved either way; editors catch up when they rejoin.
    if let Err(error) = sent {
        tracing::warn!(%error, drawing_id, "failed to broadcast drawing edit");
    }

    Ok(Ok(outcome))
}

/// Puts an older scene back. Its elements get versions above every current one, and current elements it lacks are
/// deleted the same way, so open editors take the restored scene when they reconcile instead of overriding it.
pub async fn restore(drawing_id: u64, user_id: u64, older: &str) -> laravel::Result<Drawing> {
    let _guard = WRITE_LOCK.lock().await;
    let drawing = Drawing::find_or_fail(drawing_id).await?;

    let current = parse(&drawing.scene)?;
    let mut restored = parse(older)?;
    let next = elements(&current)
        .iter()
        .filter_map(|e| e["version"].as_u64())
        .max()
        .unwrap_or(0)
        + 1;

    let mut kept: Vec<Value> = elements(&restored).to_vec();
    for element in elements(&current) {
        if !kept.iter().any(|k| k["id"] == element["id"]) {
            let mut deleted = element.clone();
            deleted["isDeleted"] = json!(true);
            kept.push(deleted);
        }
    }
    for element in &mut kept {
        element["version"] = json!(next);
    }
    restored["elements"] = Value::Array(kept);

    replace_scene(drawing, user_id, VersionReason::Restore, restored.to_string()).await
}

/// Excalidraw's own rule: the higher `version` wins, and on a tie the lower `versionNonce`.
fn merge(stored: &str, incoming: &str) -> laravel::Result<String> {
    let stored = parse(stored)?;
    let mut scene = parse(incoming)?;

    let mut merged: Vec<Value> = elements(&scene).to_vec();
    for theirs in elements(&stored) {
        match merged.iter_mut().find(|ours| ours["id"] == theirs["id"]) {
            Some(ours) if newer(theirs, ours) => *ours = theirs.clone(),
            Some(_) => {}
            None => merged.push(theirs.clone()),
        }
    }
    scene["elements"] = Value::Array(merged);

    let mut files = stored["files"].as_object().cloned().unwrap_or_default();
    files.extend(scene["files"].as_object().cloned().unwrap_or_default());
    scene["files"] = Value::Object(files);

    Ok(scene.to_string())
}

fn newer(a: &Value, b: &Value) -> bool {
    let key = |e: &Value| {
        (
            e["version"].as_u64().unwrap_or(0),
            u64::MAX - e["versionNonce"].as_u64().unwrap_or(0),
        )
    };
    key(a) > key(b)
}

fn parse(scene: &str) -> laravel::Result<Value> {
    let value: Value =
        serde_json::from_str(scene).map_err(|e| laravel::abort_with(422, format!("Invalid scene: {e}")))?;
    if value.is_object() {
        Ok(value)
    } else {
        Ok(Value::Object(Map::new()))
    }
}

fn elements(scene: &Value) -> &[Value] {
    scene["elements"].as_array().map_or(&[], Vec::as_slice)
}

/// Saves a new scene, keeping the one it replaces as a version when `reason` calls for it.
async fn replace_scene(
    mut drawing: Drawing,
    user_id: u64,
    reason: VersionReason,
    scene: String,
) -> laravel::Result<Drawing> {
    if scene != drawing.scene {
        keep_version(&drawing, user_id, reason).await?;
        update!(drawing { scene }).await?;
    }

    Ok(drawing)
}

// ponytail: versions are never pruned, same as diagrams; add retention if scenes with images grow large.
async fn keep_version(drawing: &Drawing, user_id: u64, reason: VersionReason) -> laravel::Result<()> {
    let latest = DrawingVersion::query()
        .filter(DrawingVersion::drawing_id.eq(drawing.id))
        .order_by(DrawingVersion::id.desc())
        .first()
        .await?;

    if let Some(latest) = latest {
        let unchanged = latest.scene == drawing.scene;
        let recent = !latest.created_at.plus(AUTOSAVE_EVERY_MINUTES.minutes()).is_past();

        // A burst of edits, or of restores, shares the version saved at its start.
        if unchanged || (recent && (reason == VersionReason::Autosave || reason == latest.reason)) {
            return Ok(());
        }
    }

    create!(DrawingVersion {
        drawing_id: drawing.id,
        user_id: Some(user_id),
        reason,
        scene: drawing.scene.clone(),
    })
    .await?;

    Ok(())
}

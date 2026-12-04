use laravel::broadcast;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use tokio::sync::Mutex;

use crate::models::{Diagram, DiagramVersion, VersionReason};
use crate::support::diagram_doc::{self, DiagramDoc};

// ponytail: one process-wide lock serializes every document write; switch to per-diagram locks if contention shows up...
static WRITE_LOCK: Mutex<()> = Mutex::const_new(());

/// Reverb rejects API bodies above 10 KB, so bigger updates tell clients to refetch the state instead...
const MAX_BROADCAST_BYTES: usize = 8_000;

/// Live edits are grouped: a version is kept only when the last one is older than this.
const AUTOSAVE_EVERY_MINUTES: i64 = 5;

/// Loads the latest document, runs `change` (which returns the update it produced), saves, and broadcasts.
/// The content from before the change is kept as a version when `reason` calls for it.
pub async fn change<T>(
    diagram_id: u64,
    user_id: u64,
    reason: VersionReason,
    except_socket: Option<String>,
    change: impl FnOnce(&DiagramDoc) -> laravel::Result<(T, Option<Vec<u8>>)>,
) -> laravel::Result<T> {
    let _guard = WRITE_LOCK.lock().await;

    let mut diagram = Diagram::find_or_fail(diagram_id).await?;
    let doc = DiagramDoc::load(&diagram.state)?;
    let (dbml, positions) = (doc.dbml(), doc.positions().to_string());

    let (result, update) = change(&doc)?;

    let Some(update) = update else {
        return Ok(result);
    };

    keep_version(diagram_id, user_id, reason, dbml, positions).await?;
    update!(diagram { state: doc.state() }).await?;

    broadcast_update(diagram_id, &update, except_socket).await?;

    Ok(result)
}

// ponytail: versions are never pruned; add a retention limit if a busy diagram's history grows large.
async fn keep_version(
    diagram_id: u64,
    user_id: u64,
    reason: VersionReason,
    dbml: String,
    positions: String,
) -> laravel::Result<()> {
    let latest = DiagramVersion::query()
        .filter(DiagramVersion::diagram_id.eq(diagram_id))
        .order_by(DiagramVersion::id.desc())
        .first()
        .await?;

    if let Some(latest) = latest {
        let unchanged = latest.dbml == dbml && latest.positions == positions;
        let recent = !latest.created_at.plus(AUTOSAVE_EVERY_MINUTES.minutes()).is_past();

        // A burst of edits, or of AI edits or restores, shares the version saved at its start.
        if unchanged || (recent && (reason == VersionReason::Autosave || reason == latest.reason)) {
            return Ok(());
        }
    }

    create!(DiagramVersion {
        diagram_id,
        user_id: Some(user_id),
        reason,
        dbml,
        positions,
    })
    .await?;

    Ok(())
}

async fn broadcast_update(diagram_id: u64, update: &[u8], except_socket: Option<String>) -> laravel::Result<()> {
    let encoded = diagram_doc::encode(update);

    let (event, payload) = if encoded.len() > MAX_BROADCAST_BYTES {
        ("doc.reload", json!({}))
    } else {
        ("doc.update", json!({ "update": encoded }))
    };

    let send = broadcast::presence(format!("diagram.{diagram_id}")).send_now(event, payload);

    let result = match except_socket {
        Some(socket) => send.except_socket(socket).await,
        None => send.await,
    };

    // A Reverb outage must not lose the saved edit; clients resync on reconnect...
    if let Err(error) = result {
        tracing::warn!(%error, diagram_id, "failed to broadcast diagram update");
    }

    Ok(())
}

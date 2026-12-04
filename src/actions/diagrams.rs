use laravel::broadcast;
use laravel::model::update;
use serde_json::json;
use tokio::sync::Mutex;

use crate::models::Diagram;
use crate::support::diagram_doc::{self, DiagramDoc};

// ponytail: one process-wide lock serializes every document write; switch to per-diagram locks if contention shows up...
static WRITE_LOCK: Mutex<()> = Mutex::const_new(());

/// Reverb rejects API bodies above 10 KB, so bigger updates tell clients to refetch the state instead...
const MAX_BROADCAST_BYTES: usize = 8_000;

/// Loads the latest document, runs `change` (which returns the update it produced), saves, and broadcasts.
pub async fn change<T>(
    diagram_id: u64,
    except_socket: Option<String>,
    change: impl FnOnce(&DiagramDoc) -> laravel::Result<(T, Option<Vec<u8>>)>,
) -> laravel::Result<T> {
    let _guard = WRITE_LOCK.lock().await;

    let mut diagram = Diagram::find_or_fail(diagram_id).await?;
    let doc = DiagramDoc::load(&diagram.state)?;

    let (result, update) = change(&doc)?;

    let Some(update) = update else {
        return Ok(result);
    };

    update!(diagram { state: doc.state() }).await?;

    broadcast_update(diagram_id, &update, except_socket).await?;

    Ok(result)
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

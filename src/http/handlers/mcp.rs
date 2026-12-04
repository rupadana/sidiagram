use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{
    ApiToken, Diagram, DiagramPolicy, User, VersionReason, Workspace, WorkspaceMember, WorkspacePolicy,
};
use crate::support::diagram_doc::DiagramDoc;

const PROTOCOL_VERSION: &str = "2025-06-18";

/// A minimal MCP server over Streamable HTTP: JSON-RPC requests in, JSON responses out, no SSE...
pub async fn handle(request: Request) -> laravel::Result<(StatusCode, Json<Value>)> {
    let token = request.bearer_token().map(str::to_owned).unwrap_or_default();

    let Some(user) = ApiToken::user_for(&token).await? else {
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Invalid or missing API token." })),
        ));
    };

    let message: Value = request.json()?;
    let id = message.get("id").cloned();
    let method = message["method"].as_str().unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or(Value::Null);

    let Some(id) = id else {
        return Ok((StatusCode::ACCEPTED, Json(Value::Null)));
    };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "sidiagram", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Diagrams are written in DBML (https://dbml.dbdiagram.io/docs). Read a diagram with get_diagram before editing it, and prefer edit_dbml for small changes. Edits appear live for everyone viewing the diagram.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => Ok(call(&user, &params).await),
        _ => Err(json!({ "code": -32601, "message": format!("Method not found: {method}") })),
    };

    let body = match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    };

    Ok((StatusCode::OK, Json(body)))
}

async fn call(user: &User, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let args = &params["arguments"];

    match run(user, name, args).await {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(message) => json!({ "content": [{ "type": "text", "text": message }], "isError": true }),
    }
}

async fn run(user: &User, tool: &str, args: &Value) -> Result<String, String> {
    match tool {
        "list_diagrams" => list_diagrams(user).await,
        "get_diagram" => {
            let diagram = authorized(user, args, false).await?;
            let doc = DiagramDoc::load(&diagram.state).map_err(fail)?;

            Ok(
                json!({ "id": diagram.id, "name": diagram.name, "dbml": doc.dbml(), "positions": doc.positions() })
                    .to_string(),
            )
        }
        "create_diagram" => create_diagram(user, args).await,
        "replace_dbml" => {
            let diagram = authorized(user, args, true).await?;
            let dbml = string(args, "dbml")?;

            write(user, diagram.id, VersionReason::AiEdit, move |doc| {
                Ok(Some(doc.replace_dbml(&dbml)))
            })
            .await
        }
        "edit_dbml" => {
            let diagram = authorized(user, args, true).await?;
            let (old, new) = (string(args, "old_text")?, string(args, "new_text")?);

            write(user, diagram.id, VersionReason::AiEdit, move |doc| {
                doc.edit_dbml(&old, &new).map(Some)
            })
            .await
        }
        "set_table_position" => {
            let diagram = authorized(user, args, true).await?;
            let table = string(args, "table")?;
            let (x, y) = (number(args, "x")?, number(args, "y")?);

            write(user, diagram.id, VersionReason::Autosave, move |doc| {
                Ok(Some(doc.set_position(&table, x, y)))
            })
            .await
        }
        _ => Err(format!("Unknown tool: {tool}")),
    }
}

async fn list_diagrams(user: &User) -> Result<String, String> {
    let diagrams = Diagram::visible_to(user).await.map_err(fail)?;

    let workspace_ids = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .pluck(WorkspaceMember::workspace_id)
        .await
        .map_err(fail)?;
    let workspaces = Workspace::find_many(workspace_ids).await.map_err(fail)?;

    Ok(json!({
        "workspaces": workspaces.iter().map(|w| json!({ "id": w.id, "name": w.name })).collect::<Vec<_>>(),
        "diagrams": diagrams.iter().map(|d| json!({ "id": d.id, "name": d.name, "workspace_id": d.workspace_id })).collect::<Vec<_>>(),
    })
    .to_string())
}

async fn create_diagram(user: &User, args: &Value) -> Result<String, String> {
    let workspace_id = args["workspace_id"].as_u64().ok_or("workspace_id is required")?;
    let name = string(args, "name")?;

    let workspace = Workspace::find(workspace_id)
        .await
        .map_err(fail)?
        .ok_or("Workspace not found.")?;
    if !user
        .can(WorkspacePolicy::create_diagram, &workspace)
        .await
        .map_err(fail)?
    {
        return Err("You can't create diagrams in this workspace.".into());
    }

    let diagram = Diagram::create_in(&workspace, user, &name).await.map_err(fail)?;

    if let Some(dbml) = args["dbml"].as_str() {
        write(user, diagram.id, VersionReason::AiEdit, |doc| {
            Ok(Some(doc.replace_dbml(dbml)))
        })
        .await?;
    }

    Ok(json!({ "id": diagram.id, "name": diagram.name }).to_string())
}

async fn authorized(user: &User, args: &Value, editing: bool) -> Result<Diagram, String> {
    let id = args["diagram_id"].as_u64().ok_or("diagram_id is required")?;
    let diagram = Diagram::find(id).await.map_err(fail)?.ok_or("Diagram not found.")?;

    if !user.can(DiagramPolicy::view, &diagram).await.map_err(fail)? {
        return Err("Diagram not found.".into());
    }

    if editing && !user.can(DiagramPolicy::update, &diagram).await.map_err(fail)? {
        return Err("You have read-only access to this diagram.".into());
    }

    Ok(diagram)
}

async fn write(
    user: &User,
    diagram_id: u64,
    reason: VersionReason,
    edit: impl FnOnce(&DiagramDoc) -> Result<Option<Vec<u8>>, String>,
) -> Result<String, String> {
    let outcome = actions::diagrams::change(diagram_id, user.id, reason, None, |doc| match edit(doc) {
        Ok(update) => Ok((Ok(doc.dbml()), update)),
        Err(message) => Ok((Err(message), None)),
    })
    .await
    .map_err(fail)?;

    outcome.map(|dbml| format!("Saved. Current DBML:\n\n{dbml}"))
}

fn string(args: &Value, key: &str) -> Result<String, String> {
    args[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{key} is required"))
}

fn number(args: &Value, key: &str) -> Result<f64, String> {
    args[key].as_f64().ok_or_else(|| format!("{key} must be a number"))
}

fn fail(error: laravel::Error) -> String {
    error.to_string()
}

fn tools() -> Value {
    let id = json!({ "type": "integer", "description": "The diagram's ID, from list_diagrams." });

    json!([
        {
            "name": "list_diagrams",
            "description": "List the workspaces and diagrams you can access.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "get_diagram",
            "description": "Read a diagram's DBML source and table positions.",
            "inputSchema": { "type": "object", "properties": { "diagram_id": id }, "required": ["diagram_id"] },
        },
        {
            "name": "create_diagram",
            "description": "Create a diagram in a workspace, optionally with initial DBML.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspace_id": { "type": "integer" },
                    "name": { "type": "string" },
                    "dbml": { "type": "string", "description": "Initial DBML; defaults to a sample schema." },
                },
                "required": ["workspace_id", "name"],
            },
        },
        {
            "name": "edit_dbml",
            "description": "Replace old_text with new_text in the diagram's DBML. old_text must match exactly once; include surrounding lines to make it unique. Use an empty-looking anchor like the last closing brace to append tables.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "old_text": { "type": "string" }, "new_text": { "type": "string" } },
                "required": ["diagram_id", "old_text", "new_text"],
            },
        },
        {
            "name": "replace_dbml",
            "description": "Replace the diagram's whole DBML source. Prefer edit_dbml for small changes so collaborators' concurrent edits survive.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "dbml": { "type": "string" } },
                "required": ["diagram_id", "dbml"],
            },
        },
        {
            "name": "set_table_position",
            "description": "Move a table on the canvas. table is the table name as written in DBML (schema.table for non-public schemas).",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "table": { "type": "string" }, "x": { "type": "number" }, "y": { "type": "number" } },
                "required": ["diagram_id", "table", "x", "y"],
            },
        },
    ])
}

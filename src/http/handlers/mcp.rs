use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{
    ApiToken, Diagram, DiagramPolicy, Drawing, DrawingMember, DrawingPolicy, Section, User, VersionReason, Workspace,
    WorkspaceMember, WorkspacePolicy,
};
use crate::support::diagram_doc::DiagramDoc;
use crate::support::excalidraw;

const PROTOCOL_VERSION: &str = "2025-06-18";

/// A minimal MCP server over Streamable HTTP: JSON-RPC requests in, JSON responses out, no SSE...
pub async fn handle(request: Request) -> laravel::Result<(StatusCode, Json<Value>)> {
    let token = request.bearer_token().map(str::to_owned).unwrap_or_default();

    let Some((token, user)) = ApiToken::authenticate(&token).await? else {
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
            "instructions": "Diagrams are written in DBML (https://dbml.dbdiagram.io/docs). Read a diagram with get_diagram before editing it, and prefer edit_dbml for small changes. Drawings are Excalidraw scenes: read one with get_drawing, then add, update or delete elements by id; lay shapes out on a grid (e.g. 220px apart) and connect them with arrows using start_id/end_id. Edits appear live for everyone viewing the diagram or drawing.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools_for(&token) })),
        "tools/call" => Ok(call(&token, &user, &params).await),
        _ => Err(json!({ "code": -32601, "message": format!("Method not found: {method}") })),
    };

    let body = match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    };

    Ok((StatusCode::OK, Json(body)))
}

async fn call(token: &ApiToken, user: &User, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let args = &params["arguments"];

    let outcome = match scope(name) {
        Some((section, write)) if !token.allows(section, write) => Err(format!(
            "This API token can't use {name}: it needs {} access to {}. Change the token's permissions in SiDiagram's API tokens settings.",
            if write { "read and write" } else { "read" },
            if section == Section::Diagrams {
                "diagrams"
            } else {
                "drawings"
            },
        )),
        _ => run(user, name, args).await,
    };

    match outcome {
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
        "list_drawings" => list_drawings(user).await,
        "get_drawing" => {
            let drawing = drawing(user, args, false).await?;
            let scene: Value = serde_json::from_str(&drawing.scene).map_err(|e| e.to_string())?;
            let elements = scene["elements"].as_array().map_or(&[][..], Vec::as_slice);

            Ok(
                json!({ "id": drawing.id, "name": drawing.name, "elements": excalidraw::summary(elements) })
                    .to_string(),
            )
        }
        "create_drawing" => create_drawing(user, args).await,
        "add_drawing_elements" => {
            let drawing = drawing(user, args, true).await?;
            let specs = list(args, "elements")?;
            edit_drawing(user, drawing.id, move |elements| {
                excalidraw::add(elements, &specs).map(|ids| format!("Added. New element ids: {}", ids.join(", ")))
            })
            .await
        }
        "update_drawing_elements" => {
            let drawing = drawing(user, args, true).await?;
            let changes = list(args, "elements")?;
            edit_drawing(user, drawing.id, move |elements| {
                excalidraw::update(elements, &changes).map(|n| format!("Updated {n} element(s)."))
            })
            .await
        }
        "delete_drawing_elements" => {
            let drawing = drawing(user, args, true).await?;
            let ids: Vec<String> = list(args, "ids")?
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            edit_drawing(user, drawing.id, move |elements| {
                Ok(format!("Deleted {} element(s).", excalidraw::delete(elements, &ids)))
            })
            .await
        }
        _ => Err(format!("Unknown tool: {tool}")),
    }
}

async fn list_drawings(user: &User) -> Result<String, String> {
    let memberships = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .get()
        .await
        .map_err(fail)?;
    let workspace_ids: Vec<u64> = memberships
        .iter()
        .filter(|m| m.role_in(Section::Drawings).is_some())
        .map(|m| m.workspace_id)
        .collect();
    let shared_ids = DrawingMember::query()
        .filter(DrawingMember::user_id.eq(user.id))
        .pluck(DrawingMember::drawing_id)
        .await
        .map_err(fail)?;

    let workspaces = Workspace::find_many(workspace_ids.clone()).await.map_err(fail)?;
    let drawings = Drawing::query()
        .filter(Drawing::workspace_id.is_in(workspace_ids) | Drawing::id.is_in(shared_ids))
        .order_by(Drawing::updated_at.desc())
        .get()
        .await
        .map_err(fail)?;

    Ok(json!({
        "workspaces": workspaces.iter().map(|w| json!({ "id": w.id, "name": w.name })).collect::<Vec<_>>(),
        "drawings": drawings.iter().map(|d| json!({ "id": d.id, "name": d.name, "workspace_id": d.workspace_id })).collect::<Vec<_>>(),
    })
    .to_string())
}

async fn create_drawing(user: &User, args: &Value) -> Result<String, String> {
    let workspace_id = args["workspace_id"].as_u64().ok_or("workspace_id is required")?;
    let name = string(args, "name")?;

    let workspace = Workspace::find(workspace_id)
        .await
        .map_err(fail)?
        .ok_or("Workspace not found.")?;
    if !user
        .can(WorkspacePolicy::create_drawing, &workspace)
        .await
        .map_err(fail)?
    {
        return Err("You can't create drawings in this workspace.".into());
    }

    let drawing = Drawing::create_in(&workspace, user, &name).await.map_err(fail)?;

    if let Some(specs) = args["elements"].as_array().cloned() {
        edit_drawing(user, drawing.id, move |elements| {
            excalidraw::add(elements, &specs).map(|_| ())
        })
        .await?;
    }

    Ok(json!({ "id": drawing.id, "name": drawing.name }).to_string())
}

async fn drawing(user: &User, args: &Value, editing: bool) -> Result<Drawing, String> {
    let id = args["drawing_id"].as_u64().ok_or("drawing_id is required")?;
    let drawing = Drawing::find(id).await.map_err(fail)?.ok_or("Drawing not found.")?;

    if !user.can(DrawingPolicy::view, &drawing).await.map_err(fail)? {
        return Err("Drawing not found.".into());
    }
    if editing && !user.can(DrawingPolicy::update, &drawing).await.map_err(fail)? {
        return Err("You have read-only access to this drawing.".into());
    }

    Ok(drawing)
}

async fn edit_drawing<T>(
    user: &User,
    drawing_id: u64,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, String>,
) -> Result<T, String> {
    actions::drawings::edit(drawing_id, user.id, change)
        .await
        .map_err(fail)?
}

fn list(args: &Value, key: &str) -> Result<Vec<Value>, String> {
    args[key]
        .as_array()
        .cloned()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| format!("{key} must be a non-empty array"))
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

/// The section a tool touches and whether it writes, which the token's permissions are checked against.
fn scope(tool: &str) -> Option<(Section, bool)> {
    Some(match tool {
        "list_diagrams" | "get_diagram" => (Section::Diagrams, false),
        "create_diagram" | "edit_dbml" | "replace_dbml" | "set_table_position" => (Section::Diagrams, true),
        "list_drawings" | "get_drawing" => (Section::Drawings, false),
        "create_drawing" | "add_drawing_elements" | "update_drawing_elements" | "delete_drawing_elements" => {
            (Section::Drawings, true)
        }
        _ => return None,
    })
}

/// Only the tools this token may call, so an assistant never plans around one it can't use.
fn tools_for(token: &ApiToken) -> Value {
    let all = tools();
    Value::Array(
        all.as_array()
            .into_iter()
            .flatten()
            .filter(|tool| {
                scope(tool["name"].as_str().unwrap_or_default())
                    .is_some_and(|(section, write)| token.allows(section, write))
            })
            .cloned()
            .collect(),
    )
}

fn tools() -> Value {
    let id = json!({ "type": "integer", "description": "The diagram's ID, from list_diagrams." });
    let drawing_id = json!({ "type": "integer", "description": "The drawing's ID, from list_drawings." });
    let element = json!({
        "type": "object",
        "description": "type is rectangle, ellipse, diamond, text, arrow or line. Shapes take x, y, width, height and an optional label (text centered inside). text takes x, y, text. arrow/line connect start_id to end_id (ids of existing or earlier elements in this call), or go from x,y by width,height. Optional: id (your own, to reference later in the same call), strokeColor, backgroundColor (CSS hex), fillStyle (solid, hachure, cross-hatch), strokeStyle (solid, dashed, dotted), strokeWidth, opacity.",
    });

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
        {
            "name": "list_drawings",
            "description": "List the workspaces and Excalidraw drawings you can access.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "get_drawing",
            "description": "Read a drawing's elements: id, type, position, size, text, colors, and which elements arrows connect (start_id/end_id). A label inside a shape is a text element whose containerId is the shape.",
            "inputSchema": { "type": "object", "properties": { "drawing_id": drawing_id }, "required": ["drawing_id"] },
        },
        {
            "name": "create_drawing",
            "description": "Create a drawing in a workspace, optionally with initial elements (same format as add_drawing_elements).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspace_id": { "type": "integer", "description": "From list_drawings' workspaces." },
                    "name": { "type": "string" },
                    "elements": { "type": "array", "items": element },
                },
                "required": ["workspace_id", "name"],
            },
        },
        {
            "name": "add_drawing_elements",
            "description": "Add shapes, text and arrows to a drawing. Returns the new element ids.",
            "inputSchema": {
                "type": "object",
                "properties": { "drawing_id": drawing_id, "elements": { "type": "array", "items": element } },
                "required": ["drawing_id", "elements"],
            },
        },
        {
            "name": "update_drawing_elements",
            "description": "Change existing elements by id: move or resize (x, y, width, height), recolor or restyle, or change a text element's text (for a shape's label, update its text element).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "drawing_id": drawing_id,
                    "elements": { "type": "array", "items": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } },
                },
                "required": ["drawing_id", "elements"],
            },
        },
        {
            "name": "delete_drawing_elements",
            "description": "Delete elements by id; labels inside deleted shapes go with them.",
            "inputSchema": {
                "type": "object",
                "properties": { "drawing_id": drawing_id, "ids": { "type": "array", "items": { "type": "string" } } },
                "required": ["drawing_id", "ids"],
            },
        },
    ])
}

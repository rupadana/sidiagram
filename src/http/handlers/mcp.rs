use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{
    ApiToken, Diagram, DiagramKind, DiagramPolicy, Drawing, DrawingMember, DrawingPolicy, Section, User, VersionReason,
    Workspace, WorkspaceMember, WorkspacePolicy,
};
use crate::support::diagram_doc::DiagramDoc;
use crate::support::diagram_layout;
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
            "instructions": "Diagrams are written in DBML (https://dbml.dbdiagram.io/docs) or, when their kind is mermaid, in Mermaid (https://mermaid.js.org); list_diagrams shows each kind, and edit_dbml/replace_dbml edit either. Read a diagram with get_diagram before editing it, and prefer edit_dbml for small changes. A DBML diagram's canvas also holds frames (labelled boxes that group tables) and sticky notes, outside the DBML: get_diagram lists them with each table's position and size. To tidy a diagram, create a frame per area with add_canvas_items, then arrange_tables with tables and frame_id to lay those tables out inside it (the frame grows to fit); add notes next to what they explain. Use set_table_positions for exact placement. Drawings are Excalidraw scenes: read one with get_drawing, then add, update or delete elements by id; lay shapes out on a grid (e.g. 220px apart) and connect them with arrows using start_id/end_id. Edits appear live for everyone viewing the diagram or drawing.",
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

            if diagram.kind == DiagramKind::Mermaid {
                return Ok(
                    json!({ "id": diagram.id, "name": diagram.name, "kind": diagram.kind, "source": doc.dbml() })
                        .to_string(),
                );
            }
            let positions = doc.positions();
            let (tables, _) = diagram_layout::read(&doc.dbml());
            let tables: Vec<Value> = tables
                .iter()
                .map(|t| {
                    let at = &positions[&t.name];
                    json!({ "name": t.name, "x": at["x"], "y": at["y"], "width": t.width, "height": t.height })
                })
                .collect();

            Ok(json!({
                "id": diagram.id,
                "name": diagram.name,
                "kind": diagram.kind,
                "dbml": doc.dbml(),
                "tables": tables,
                "canvas": doc.canvas(),
            })
            .to_string())
        }
        "create_diagram" => create_diagram(user, args).await,
        "replace_dbml" => {
            let diagram = authorized(user, args, true).await?;
            let dbml = string(args, "dbml")?;

            write_dbml(user, diagram.id, move |doc| Ok(doc.replace_dbml(&dbml))).await
        }
        "edit_dbml" => {
            let diagram = authorized(user, args, true).await?;
            let (old, new) = (string(args, "old_text")?, string(args, "new_text")?);

            write_dbml(user, diagram.id, move |doc| doc.edit_dbml(&old, &new)).await
        }
        "set_table_positions" => {
            let diagram = canvas_diagram(user, args).await?;
            let moves = list(args, "positions")?
                .iter()
                .map(|p| Ok((string(p, "table")?, number(p, "x")?, number(p, "y")?)))
                .collect::<Result<Vec<_>, String>>()?;

            write(user, diagram.id, move |doc| {
                Ok((format!("Moved {} tables.", moves.len()), doc.set_positions(&moves)))
            })
            .await
        }
        "arrange_tables" => {
            let diagram = canvas_diagram(user, args).await?;
            let only: Option<Vec<String>> = args["tables"]
                .as_array()
                .map(|names| names.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect());
            let frame_id = args["frame_id"].as_str().map(str::to_owned);

            write(user, diagram.id, move |doc| arrange(doc, only, frame_id)).await
        }
        "add_canvas_items" => {
            let diagram = canvas_diagram(user, args).await?;
            let items = list(args, "items")?
                .iter()
                .map(|item| Ok((excalidraw::new_id(), canvas_item(None, item)?)))
                .collect::<Result<Vec<_>, String>>()?;

            write(user, diagram.id, move |doc| {
                let ids: Vec<&String> = items.iter().map(|(id, _)| id).collect();
                Ok((json!({ "added": ids }).to_string(), doc.set_canvas(&items, &[])))
            })
            .await
        }
        "update_canvas_items" => {
            let diagram = canvas_diagram(user, args).await?;
            let changes = list(args, "items")?;

            write(user, diagram.id, move |doc| {
                let canvas = doc.canvas();
                let items = changes
                    .iter()
                    .map(|change| {
                        let id = string(change, "id")?;
                        let current = canvas.get(&id).ok_or(format!("No frame or note with id {id}."))?;
                        Ok((id, canvas_item(Some(current), change)?))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok((format!("Updated {} items.", items.len()), doc.set_canvas(&items, &[])))
            })
            .await
        }
        "delete_canvas_items" => {
            let diagram = canvas_diagram(user, args).await?;
            let ids: Vec<String> = list(args, "ids")?
                .iter()
                .filter_map(|id| id.as_str().map(str::to_owned))
                .collect();

            write(user, diagram.id, move |doc| {
                Ok((format!("Deleted {} items.", ids.len()), doc.set_canvas(&[], &ids)))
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
        "diagrams": diagrams.iter().map(|d| json!({ "id": d.id, "name": d.name, "kind": d.kind, "workspace_id": d.workspace_id })).collect::<Vec<_>>(),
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

    let kind = match args["kind"].as_str().unwrap_or("dbml") {
        "dbml" => DiagramKind::Dbml,
        "mermaid" => DiagramKind::Mermaid,
        other => return Err(format!("kind must be dbml or mermaid, not {other}.")),
    };
    let diagram = Diagram::create_in(&workspace, user, &name, kind).await.map_err(fail)?;

    if let Some(dbml) = args["dbml"].as_str() {
        write_dbml(user, diagram.id, |doc| Ok(doc.replace_dbml(dbml))).await?;
    }

    Ok(json!({ "id": diagram.id, "name": diagram.name, "kind": diagram.kind }).to_string())
}

/// A DBML diagram the user may edit: only those have a table canvas with positions, frames and notes.
async fn canvas_diagram(user: &User, args: &Value) -> Result<Diagram, String> {
    let diagram = authorized(user, args, true).await?;
    if diagram.kind == DiagramKind::Mermaid {
        return Err("This is a Mermaid diagram: it has no table canvas, frames or notes. Edit its Mermaid source with edit_dbml or replace_dbml; the editor lays it out.".into());
    }

    Ok(diagram)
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

/// Runs `edit` on the latest document; it returns the reply for the AI and the update to save and broadcast.
async fn write(
    user: &User,
    diagram_id: u64,
    edit: impl FnOnce(&DiagramDoc) -> Result<(String, Vec<u8>), String>,
) -> Result<String, String> {
    actions::diagrams::change(diagram_id, user.id, VersionReason::AiEdit, None, |doc| {
        match edit(doc) {
            Ok((reply, update)) => Ok((Ok(reply), Some(update))),
            Err(message) => Ok((Err(message), None)),
        }
    })
    .await
    .map_err(fail)?
}

async fn write_dbml(
    user: &User,
    diagram_id: u64,
    edit: impl FnOnce(&DiagramDoc) -> Result<Vec<u8>, String>,
) -> Result<String, String> {
    write(user, diagram_id, |doc| {
        let update = edit(doc)?;
        Ok((format!("Saved. Current source:\n\n{}", doc.dbml()), update))
    })
    .await
}

/// Lays out `only` (default: every table) along their relationships, inside `frame_id` when given,
/// growing that frame to fit. Otherwise the layout starts where the top-left table already is.
fn arrange(doc: &DiagramDoc, only: Option<Vec<String>>, frame_id: Option<String>) -> Result<(String, Vec<u8>), String> {
    const PADDING: f64 = 40.0;
    let (mut tables, refs) = diagram_layout::read(&doc.dbml());
    if let Some(only) = &only {
        let missing: Vec<&String> = only.iter().filter(|n| !tables.iter().any(|t| &t.name == *n)).collect();
        if !missing.is_empty() {
            return Err(format!("No such tables: {missing:?}. Use the names get_diagram lists."));
        }
        tables.retain(|t| only.contains(&t.name));
    }
    if tables.is_empty() {
        return Err("There are no tables to arrange.".into());
    }

    let canvas = doc.canvas();
    let frame = frame_id
        .as_ref()
        .map(|id| {
            canvas
                .get(id)
                .filter(|f| f["kind"] == "frame")
                .ok_or(format!("No frame with id {id}."))
        })
        .transpose()?;

    let positions = doc.positions();
    let origin = match frame {
        Some(frame) => (num(&frame["x"]) + PADDING, num(&frame["y"]) + PADDING),
        None => tables
            .iter()
            .filter_map(|t| positions.get(&t.name))
            .fold(None, |min: Option<(f64, f64)>, at| {
                let (x, y) = (num(&at["x"]), num(&at["y"]));
                Some(min.map_or((x, y), |(mx, my)| (mx.min(x), my.min(y))))
            })
            .unwrap_or((0.0, 0.0)),
    };

    let (placed, (width, height)) = diagram_layout::arrange(&tables, &refs, origin);
    let mut update = doc.set_positions(&placed);
    let mut reply = format!(
        "Arranged {} tables in a {width:.0}x{height:.0} area at ({:.0}, {:.0}).",
        placed.len(),
        origin.0,
        origin.1
    );

    if let (Some(id), Some(frame)) = (frame_id, frame) {
        let mut grown = frame.clone();
        grown["width"] = json!(num(&frame["width"]).max(width + PADDING * 2.0));
        grown["height"] = json!(num(&frame["height"]).max(height + PADDING * 2.0));
        let resized = doc.set_canvas(&[(id, grown)], &[]);
        update = yrs::merge_updates_v1([update.as_slice(), resized.as_slice()]).map_err(|e| e.to_string())?;
        reply.push_str(" The frame was grown to fit them.");
    }

    Ok((reply, update))
}

/// Validates a frame or note, filling unspecified fields from `current` (an update) or the defaults (a new item).
fn canvas_item(current: Option<&Value>, input: &Value) -> Result<Value, String> {
    let pick = |key: &str| {
        input
            .get(key)
            .filter(|v| !v.is_null())
            .or_else(|| current.and_then(|c| c.get(key)))
    };
    let kind = pick("kind").and_then(Value::as_str).unwrap_or("note");
    let (default_width, default_height) = match kind {
        "note" => (200.0, 140.0),
        "frame" => (560.0, 360.0),
        other => return Err(format!("kind must be note or frame, not {other}.")),
    };
    let color = pick("color").and_then(Value::as_str).unwrap_or("yellow");
    if !["yellow", "pink", "blue", "green"].contains(&color) {
        return Err(format!("color must be yellow, pink, blue or green, not {color}."));
    }
    let number = |key: &str, default: f64| pick(key).and_then(Value::as_f64).unwrap_or(default);

    Ok(json!({
        "kind": kind,
        "x": number("x", 0.0),
        "y": number("y", 0.0),
        "width": number("width", default_width).max(40.0),
        "height": number("height", default_height).max(40.0),
        "text": pick("text").and_then(Value::as_str).unwrap_or_default(),
        "color": color,
    }))
}

fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default()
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
        "create_diagram"
        | "edit_dbml"
        | "replace_dbml"
        | "set_table_positions"
        | "arrange_tables"
        | "add_canvas_items"
        | "update_canvas_items"
        | "delete_canvas_items" => (Section::Diagrams, true),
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
    let canvas_item = json!({
        "type": "object",
        "description": "kind is note (a sticky note; text is its content) or frame (a labelled box drawn behind tables; text is its title). x, y is the top-left corner; width and height default to 200x140 for notes and 560x360 for frames. color is yellow, pink, blue or green (default yellow). id is required only when updating.",
        "properties": {
            "id": { "type": "string" },
            "kind": { "type": "string", "enum": ["note", "frame"] },
            "text": { "type": "string" },
            "color": { "type": "string", "enum": ["yellow", "pink", "blue", "green"] },
            "x": { "type": "number" }, "y": { "type": "number" },
            "width": { "type": "number" }, "height": { "type": "number" },
        },
    });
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
            "description": "Read a diagram: its DBML, every table's position and size (x, y, width, height), and its frames and sticky notes (canvas, keyed by id).",
            "inputSchema": { "type": "object", "properties": { "diagram_id": id }, "required": ["diagram_id"] },
        },
        {
            "name": "create_diagram",
            "description": "Create a diagram in a workspace: kind dbml (the default, a database diagram with a table canvas) or mermaid (any Mermaid diagram: flowchart, sequence, class, state, ER, gantt...), optionally with its initial source.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspace_id": { "type": "integer" },
                    "name": { "type": "string" },
                    "kind": { "type": "string", "enum": ["dbml", "mermaid"] },
                    "dbml": { "type": "string", "description": "Initial source: DBML, or Mermaid for kind mermaid. Defaults to a sample." },
                },
                "required": ["workspace_id", "name"],
            },
        },
        {
            "name": "edit_dbml",
            "description": "Replace old_text with new_text in the diagram's source (DBML, or Mermaid for Mermaid diagrams). old_text must match exactly once; include surrounding lines to make it unique. Use an empty-looking anchor like the last closing brace to append tables.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "old_text": { "type": "string" }, "new_text": { "type": "string" } },
                "required": ["diagram_id", "old_text", "new_text"],
            },
        },
        {
            "name": "replace_dbml",
            "description": "Replace the diagram's whole source (DBML, or Mermaid for Mermaid diagrams). Prefer edit_dbml for small changes so collaborators' concurrent edits survive.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "dbml": { "type": "string" } },
                "required": ["diagram_id", "dbml"],
            },
        },
        {
            "name": "set_table_positions",
            "description": "Move tables on the canvas: x, y is a table's top-left corner. table is the name get_diagram lists (schema.table outside the public schema).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "diagram_id": id,
                    "positions": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": { "table": { "type": "string" }, "x": { "type": "number" }, "y": { "type": "number" } },
                            "required": ["table", "x", "y"],
                        },
                    },
                },
                "required": ["diagram_id", "positions"],
            },
        },
        {
            "name": "arrange_tables",
            "description": "Auto-arrange tables left to right along their relationships, like the editor's Auto arrange button. Pass tables to arrange only some of them, and frame_id to place them inside that frame, which grows to fit. Without frame_id the layout starts at the arranged tables' top-left corner.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "diagram_id": id,
                    "tables": { "type": "array", "items": { "type": "string" }, "description": "Table names; defaults to every table." },
                    "frame_id": { "type": "string", "description": "A frame's id from get_diagram's canvas." },
                },
                "required": ["diagram_id"],
            },
        },
        {
            "name": "add_canvas_items",
            "description": "Add frames or sticky notes to a diagram's canvas. Returns their ids.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "items": { "type": "array", "items": canvas_item } },
                "required": ["diagram_id", "items"],
            },
        },
        {
            "name": "update_canvas_items",
            "description": "Change frames or sticky notes: give each item's id and only the fields to change (text, color, x, y, width, height).",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "items": { "type": "array", "items": canvas_item } },
                "required": ["diagram_id", "items"],
            },
        },
        {
            "name": "delete_canvas_items",
            "description": "Delete frames or sticky notes by id. Tables inside a frame stay where they are.",
            "inputSchema": {
                "type": "object",
                "properties": { "diagram_id": id, "ids": { "type": "array", "items": { "type": "string" } } },
                "required": ["diagram_id", "ids"],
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

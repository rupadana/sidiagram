use app::models::{
    ApiToken, Diagram, DiagramKind, DiagramVersion, Role, SectionAccess, User, VersionReason, Workspace,
    WorkspaceMember,
};
use app::support::diagram_doc::{self, DiagramDoc};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn setup() -> laravel::Result<(User, Workspace, Diagram)> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let diagram = Diagram::create_in(&workspace, &owner, "Schema", DiagramKind::Dbml).await?;

    Ok((owner, workspace, diagram))
}

async fn member(workspace: &Workspace, role: Role) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let access = if role == Role::Viewer {
        SectionAccess::View
    } else {
        SectionAccess::Edit
    };
    create!(WorkspaceMember {
        workspace_id: workspace.id,
        user_id: user.id,
        role,
        diagrams_access: access,
        drawings_access: access,
    })
    .await?;

    Ok(user)
}

fn edit(diagram: &Diagram, old: &str, new: &str) -> String {
    let doc = DiagramDoc::load(&diagram.state).unwrap();
    diagram_doc::encode(&doc.edit_dbml(old, new).unwrap())
}

#[laravel::test]
async fn diagram_access_follows_roles(app: Application) -> laravel::Result<()> {
    let (_, workspace, diagram) = setup().await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let editor = member(&workspace, Role::Editor).await?;
    let outsider = User::factory().create().await?;
    let broadcasts = broadcast::fake();
    let url = format!("/diagrams/{}/state", diagram.id);
    let update = edit(&diagram, "Table users", "Table people");

    app.get("/login").await.assert_ok();
    app.get(format!("/diagrams/{}", diagram.id))
        .await
        .assert_redirect_to("/login");

    app.get(format!("/diagrams/{}", diagram.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get(format!("/diagrams/{}", diagram.id))
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Diagrams/Show");

    app.put(&url)
        .acting_as(&outsider)
        .json(json!({ "update": update }))
        .await
        .assert_not_found();
    app.put(&url)
        .acting_as(&viewer)
        .json(json!({ "update": update }))
        .await
        .assert_forbidden();
    app.put(&url)
        .acting_as(&editor)
        .json(json!({ "update": update }))
        .await
        .assert_ok();

    let saved = Diagram::find_or_fail(diagram.id).await?;
    assert!(DiagramDoc::load(&saved.state)?.dbml().contains("Table people"));
    assert_eq!(broadcasts.broadcast_named("doc.update").len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_admins_manage_members_and_only_owners_grant_owner(app: Application) -> laravel::Result<()> {
    let (_, workspace, _) = setup().await?;
    let admin = member(&workspace, Role::Admin).await?;
    let editor = member(&workspace, Role::Editor).await?;
    let invitee = User::factory().create().await?;
    let url = format!("/workspaces/{}/members", workspace.id);

    app.post(&url)
        .acting_as(&editor)
        .form([
            ("email", invitee.email.as_str()),
            ("role", "viewer"),
            ("diagrams_access", "view"),
            ("drawings_access", "view"),
        ])
        .await
        .assert_forbidden();

    app.post(&url)
        .acting_as(&admin)
        .form([
            ("email", invitee.email.as_str()),
            ("role", "owner"),
            ("diagrams_access", "view"),
            ("drawings_access", "view"),
        ])
        .await
        .assert_forbidden();

    app.post(&url)
        .acting_as(&admin)
        .form([
            ("email", invitee.email.as_str()),
            ("role", "viewer"),
            ("diagrams_access", "view"),
            ("drawings_access", "view"),
        ])
        .await
        .assert_redirect();

    assert_eq!(workspace.role_of(&invitee).await?, Some(Role::Viewer));

    Ok(())
}

#[laravel::test]
async fn mcp_tools_respect_permissions(app: Application) -> laravel::Result<()> {
    let (owner, workspace, diagram) = setup().await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let (_, owner_token) = ApiToken::issue(&owner, "test", SectionAccess::Edit, SectionAccess::Edit).await?;
    let (_, viewer_token) = ApiToken::issue(&viewer, "test", SectionAccess::Edit, SectionAccess::Edit).await?;
    let _broadcasts = broadcast::fake();

    let call = |name: &str, arguments: serde_json::Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let edit = call(
        "edit_dbml",
        json!({ "diagram_id": diagram.id, "old_text": "Table posts", "new_text": "Table articles" }),
    );

    app.post("/mcp").json(edit.clone()).await.assert_unauthorized();

    app.post("/mcp")
        .token(&viewer_token)
        .json(edit.clone())
        .await
        .assert_ok()
        .assert_json_path("result.isError", true);

    app.post("/mcp")
        .token(&owner_token)
        .json(edit)
        .await
        .assert_ok()
        .assert_json_missing_path("result.isError");

    let saved = Diagram::find_or_fail(diagram.id).await?;
    assert!(DiagramDoc::load(&saved.state)?.dbml().contains("Table articles"));

    app.post("/mcp")
        .token(&owner_token)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .await
        .assert_json_count_at("result.tools", 16);

    Ok(())
}

#[laravel::test]
async fn ai_tidies_a_diagram_into_frames_with_notes(app: Application) -> laravel::Result<()> {
    let (owner, _, diagram) = setup().await?;
    let (_, token) = ApiToken::issue(&owner, "test", SectionAccess::Edit, SectionAccess::None).await?;
    let broadcasts = broadcast::fake();
    let call = |name: &str, arguments: serde_json::Value| {
        let mut arguments = arguments;
        arguments["diagram_id"] = json!(diagram.id);
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })
    };
    let text = |response: &serde_json::Value| -> serde_json::Value {
        serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };

    let added = app
        .post("/mcp")
        .token(&token)
        .json(call(
            "add_canvas_items",
            json!({ "items": [
            { "kind": "frame", "text": "Content", "x": 1000, "y": 0, "width": 100, "height": 100 },
            { "kind": "note", "text": "Posts belong to users", "color": "blue", "x": 1000, "y": 500 },
        ] }),
        ))
        .await;
    added.assert_ok().assert_json_missing_path("result.isError");
    let ids = text(&added.json())["added"].clone();
    let frame = ids[0].as_str().unwrap().to_string();

    app.post("/mcp")
        .token(&token)
        .json(call(
            "arrange_tables",
            json!({ "tables": ["users", "posts"], "frame_id": frame }),
        ))
        .await
        .assert_json_missing_path("result.isError");
    app.post("/mcp")
        .token(&token)
        .json(call(
            "update_canvas_items",
            json!({ "items": [{ "id": ids[1], "color": "pink" }] }),
        ))
        .await
        .assert_json_missing_path("result.isError");
    app.post("/mcp")
        .token(&token)
        .json(call("add_canvas_items", json!({ "items": [{ "kind": "circle" }] })))
        .await
        .assert_json_path("result.isError", true);

    let read = app
        .post("/mcp")
        .token(&token)
        .json(call("get_diagram", json!({})))
        .await;
    let diagram = text(&read.json());
    let (frame_item, note) = (&diagram["canvas"][&frame], &diagram["canvas"][ids[1].as_str().unwrap()]);
    assert_eq!(note["color"], "pink");
    assert_eq!(note["text"], "Posts belong to users");

    // Both tables now sit inside the frame, which grew to hold them.
    for table in diagram["tables"].as_array().unwrap() {
        let (x, y) = (table["x"].as_f64().unwrap(), table["y"].as_f64().unwrap());
        let right = x + table["width"].as_f64().unwrap();
        let bottom = y + table["height"].as_f64().unwrap();
        assert!(x >= 1000.0 && y >= 0.0, "{table}");
        assert!(right <= 1000.0 + frame_item["width"].as_f64().unwrap(), "{table}");
        assert!(bottom <= frame_item["height"].as_f64().unwrap(), "{table}");
    }
    assert_eq!(broadcasts.broadcast_named("doc.update").len(), 3);

    Ok(())
}

#[laravel::test]
async fn versions_keep_earlier_content_and_restore_it(app: Application) -> laravel::Result<()> {
    let (_, workspace, diagram) = setup().await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let editor = member(&workspace, Role::Editor).await?;
    let outsider = User::factory().create().await?;
    let broadcasts = broadcast::fake();
    let state = format!("/diagrams/{}/state", diagram.id);
    let versions = format!("/diagrams/{}/versions", diagram.id);
    let original = DiagramDoc::load(&diagram.state)?.dbml();

    app.put(&state)
        .acting_as(&editor)
        .json(json!({ "update": edit(&diagram, "Table users", "Table people") }))
        .await
        .assert_ok();
    let diagram = Diagram::find_or_fail(diagram.id).await?;
    app.put(&state)
        .acting_as(&editor)
        .json(json!({ "update": edit(&diagram, "Table posts", "Table articles") }))
        .await
        .assert_ok();

    // Edits within a few minutes of each other share one version: the content from before the first.
    let saved = DiagramVersion::query()
        .filter(DiagramVersion::diagram_id.eq(diagram.id))
        .get()
        .await?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].dbml, original);

    app.get(&versions).acting_as(&outsider).await.assert_not_found();
    app.get(&versions)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json_path("versions.0.reason", "autosave");

    let restore = format!("{versions}/{}/restore", saved[0].id);
    app.post(&restore).acting_as(&viewer).await.assert_forbidden();
    app.post(&restore).acting_as(&editor).await.assert_ok();

    let restored = Diagram::find_or_fail(diagram.id).await?;
    assert_eq!(DiagramDoc::load(&restored.state)?.dbml(), original);
    assert!(!broadcasts.broadcast_named("doc.update").is_empty());

    // The content the restore replaced is kept too, so the restore can be undone.
    let latest = DiagramVersion::query()
        .filter(DiagramVersion::diagram_id.eq(diagram.id))
        .order_by(DiagramVersion::id.desc())
        .first()
        .await?
        .unwrap();
    assert_eq!(latest.reason, VersionReason::Restore);
    assert!(latest.dbml.contains("Table articles"));

    app.travel(6.minutes());
    app.put(&state)
        .acting_as(&editor)
        .json(json!({ "update": edit(&restored, "Table users", "Table members") }))
        .await
        .assert_ok();
    assert_eq!(
        DiagramVersion::query()
            .filter(DiagramVersion::diagram_id.eq(diagram.id))
            .count()
            .await?,
        3
    );

    Ok(())
}

#[laravel::test]
async fn section_access_hides_or_limits_each_section(app: Application) -> laravel::Result<()> {
    let (_, workspace, diagram) = setup().await?;
    let drawing = app::models::Drawing::create_in(&workspace, &User::factory().create().await?, "Flow").await?;
    let user = User::factory().create().await?;
    create!(WorkspaceMember {
        workspace_id: workspace.id,
        user_id: user.id,
        role: Role::Editor,
        diagrams_access: SectionAccess::View,
        drawings_access: SectionAccess::None,
    })
    .await?;

    app.get(format!("/diagrams/{}", diagram.id))
        .acting_as(&user)
        .await
        .assert_ok();
    app.post(format!("/workspaces/{}/diagrams", workspace.id))
        .acting_as(&user)
        .form([("name", "New")])
        .await
        .assert_forbidden();

    app.get(format!("/drawings/{}", drawing.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("/workspaces/{}/drawings", workspace.id))
        .acting_as(&user)
        .form([("name", "New")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admins_change_a_members_section_access(app: Application) -> laravel::Result<()> {
    let (owner, workspace, _) = setup().await?;
    let user = member(&workspace, Role::Editor).await?;
    let id = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .value(WorkspaceMember::id)
        .await?
        .unwrap();

    app.put(format!("/workspaces/{}/members/{id}", workspace.id))
        .acting_as(&owner)
        .json(serde_json::json!({ "role": "editor", "diagrams_access": "none", "drawings_access": "edit" }))
        .await
        .assert_redirect();

    let member = WorkspaceMember::find(id).await?.unwrap();
    assert_eq!(member.diagrams_access, SectionAccess::None);
    assert!(Diagram::visible_to(&user).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn discover_lists_recently_opened_documents_in_the_active_workspace(app: Application) -> laravel::Result<()> {
    let (owner, workspace, diagram) = setup().await?;
    let other = Workspace::create_for(&owner, "Other").await?;
    let elsewhere = Diagram::create_in(&other, &owner, "Elsewhere", DiagramKind::Dbml).await?;

    app.get(format!("/diagrams/{}", diagram.id))
        .acting_as(&owner)
        .await
        .assert_ok();
    app.get(format!("/diagrams/{}", elsewhere.id))
        .acting_as(&owner)
        .await
        .assert_ok();

    // Opening a document makes its workspace the active one.
    let owner = User::find(owner.id).await?.unwrap();
    assert_eq!(owner.current_workspace_id, Some(other.id));
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Discover")
        .has_count("recent", 1)
        .equals("recent.0.name", "Elsewhere");

    app.put("/current-workspace")
        .acting_as(&owner)
        .json(serde_json::json!({ "workspace_id": workspace.id }))
        .await
        .assert_redirect();
    let owner = User::find(owner.id).await?.unwrap();
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Discover")
        .has_count("recent", 1)
        .equals("recent.0.name", "Schema");

    // Someone outside a workspace can't switch to it.
    let stranger = User::factory().create().await?;
    app.put("/current-workspace")
        .acting_as(&stranger)
        .json(serde_json::json!({ "workspace_id": workspace.id }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn editors_keep_a_png_preview_for_the_list(app: Application) -> laravel::Result<()> {
    let (owner, workspace, diagram) = setup().await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let outsider = User::factory().create().await?;
    let url = format!("/diagrams/{}/preview", diagram.id);
    // The 8-byte PNG signature plus one byte, base64-encoded.
    let png = serde_json::json!({ "preview": "iVBORw0KGgoA" });

    app.get(&url).acting_as(&owner).await.assert_not_found();

    app.put(&url)
        .acting_as(&owner)
        .json(serde_json::json!({ "preview": "PHN2Zz48L3N2Zz4=" }))
        .await
        .assert_status(422);
    app.put(&url)
        .acting_as(&viewer)
        .json(png.clone())
        .await
        .assert_forbidden();
    app.put(&url).acting_as(&owner).json(png).await.assert_ok();

    app.get(&url)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get(&url).acting_as(&outsider).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn mermaid_diagrams_keep_their_source_and_have_no_canvas(app: Application) -> laravel::Result<()> {
    let (owner, workspace, _) = setup().await?;
    let (_, token) = ApiToken::issue(&owner, "test", SectionAccess::Edit, SectionAccess::None).await?;
    let _broadcasts = broadcast::fake();

    app.post(format!("/workspaces/{}/diagrams", workspace.id))
        .acting_as(&owner)
        .form([("name", "Signup flow"), ("kind", "mermaid")])
        .await
        .assert_redirect();
    let created = Diagram::query()
        .filter(Diagram::name.eq("Signup flow"))
        .first_or_fail()
        .await?;
    assert_eq!(created.kind, DiagramKind::Mermaid);
    assert!(DiagramDoc::load(&created.state)?.dbml().starts_with("flowchart"));

    app.get(format!("/diagrams/{}", created.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Diagrams/Show")
        .equals("diagram.kind", "mermaid");

    let call = |name: &str, arguments: serde_json::Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let made = app
        .post("/mcp")
        .token(&token)
        .json(call(
            "create_diagram",
            json!({ "workspace_id": workspace.id, "name": "Checkout", "kind": "mermaid", "dbml": "sequenceDiagram\n  A->>B: pay\n" }),
        ))
        .await;
    made.assert_json_missing_path("result.isError");
    let id = Diagram::query()
        .filter(Diagram::name.eq("Checkout"))
        .first_or_fail()
        .await?
        .id;

    app.post("/mcp")
        .token(&token)
        .json(call(
            "edit_dbml",
            json!({ "diagram_id": id, "old_text": "pay", "new_text": "pays" }),
        ))
        .await
        .assert_json_missing_path("result.isError");
    let read = app
        .post("/mcp")
        .token(&token)
        .json(call("get_diagram", json!({ "diagram_id": id })))
        .await;
    let text = read.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    let diagram: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(diagram["kind"], "mermaid");
    assert_eq!(
        diagram["source"].as_str().map(str::trim_end),
        Some("sequenceDiagram\n  A->>B: pays")
    );

    app.post("/mcp")
        .token(&token)
        .json(call("arrange_tables", json!({ "diagram_id": id })))
        .await
        .assert_json_path("result.isError", true);

    Ok(())
}

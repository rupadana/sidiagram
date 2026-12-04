use app::models::{ApiToken, Diagram, DiagramVersion, Role, User, VersionReason, Workspace, WorkspaceMember};
use app::support::diagram_doc::{self, DiagramDoc};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn setup() -> laravel::Result<(User, Workspace, Diagram)> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let diagram = Diagram::create_in(&workspace, &owner, "Schema").await?;

    Ok((owner, workspace, diagram))
}

async fn member(workspace: &Workspace, role: Role) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(WorkspaceMember {
        workspace_id: workspace.id,
        user_id: user.id,
        role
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
        .form([("email", invitee.email.as_str()), ("role", "viewer")])
        .await
        .assert_forbidden();

    app.post(&url)
        .acting_as(&admin)
        .form([("email", invitee.email.as_str()), ("role", "owner")])
        .await
        .assert_forbidden();

    app.post(&url)
        .acting_as(&admin)
        .form([("email", invitee.email.as_str()), ("role", "viewer")])
        .await
        .assert_redirect();

    assert_eq!(workspace.role_of(&invitee).await?, Some(Role::Viewer));

    Ok(())
}

#[laravel::test]
async fn mcp_tools_respect_permissions(app: Application) -> laravel::Result<()> {
    let (owner, workspace, diagram) = setup().await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let (_, owner_token) = ApiToken::issue(&owner, "test").await?;
    let (_, viewer_token) = ApiToken::issue(&viewer, "test").await?;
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
        .assert_json_count_at("result.tools", 6);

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

use app::models::{ApiToken, Diagram, Role, User, Workspace, WorkspaceMember};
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

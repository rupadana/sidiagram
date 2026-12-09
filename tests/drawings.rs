use app::models::{
    ApiToken, Drawing, DrawingVersion, Role, SectionAccess, User, VersionReason, Workspace, WorkspaceMember,
};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;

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

#[laravel::test]
async fn drawing_access_follows_workspace_roles(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let editor = member(&workspace, Role::Editor).await?;
    let outsider = User::factory().create().await?;

    app.post(format!("/workspaces/{}/drawings", workspace.id))
        .acting_as(&viewer)
        .form([("name", "Flow")])
        .await
        .assert_forbidden();
    app.post(format!("/workspaces/{}/drawings", workspace.id))
        .acting_as(&editor)
        .form([("name", "Flow")])
        .await
        .assert_redirect();

    let drawing = Drawing::query().first().await?.unwrap();
    let url = format!("/drawings/{}", drawing.id);
    let scene = format!("{url}/scene");
    let body = json!({ "scene": r#"{"elements":[{"id":"a","type":"rectangle"}]}"# });

    app.get("/drawings")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Drawings/Index");
    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.get(&url)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Drawings/Show");

    app.put(&scene)
        .acting_as(&outsider)
        .json(body.clone())
        .await
        .assert_not_found();
    app.put(&scene)
        .acting_as(&viewer)
        .json(body.clone())
        .await
        .assert_forbidden();
    app.put(&scene)
        .acting_as(&editor)
        .json(json!({ "scene": "not json" }))
        .await
        .assert_unprocessable();
    app.put(&scene).acting_as(&editor).json(body).await.assert_ok();
    assert!(Drawing::find_or_fail(drawing.id).await?.scene.contains("rectangle"));

    app.put(&url)
        .acting_as(&editor)
        .form([("name", "Renamed")])
        .await
        .assert_redirect();
    assert_eq!(Drawing::find_or_fail(drawing.id).await?.name, "Renamed");

    app.delete(&url).acting_as(&editor).await.assert_forbidden();
    app.delete(&url).acting_as(&owner).await.assert_redirect_to("/drawings");
    assert!(Drawing::find(drawing.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn versions_keep_earlier_scenes_and_restore_them(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let drawing = Drawing::create_in(&workspace, &owner, "Flow").await?;
    let viewer = member(&workspace, Role::Viewer).await?;
    let editor = member(&workspace, Role::Editor).await?;
    let outsider = User::factory().create().await?;
    let scene = format!("/drawings/{}/scene", drawing.id);
    let versions = format!("/drawings/{}/versions", drawing.id);
    let with = |kind: &str| json!({ "scene": format!(r#"{{"elements":[{{"id":"a","type":"{kind}"}}]}}"#) });

    app.put(&scene)
        .acting_as(&editor)
        .json(with("rectangle"))
        .await
        .assert_ok();
    app.put(&scene)
        .acting_as(&editor)
        .json(with("ellipse"))
        .await
        .assert_ok();

    // Saves within a few minutes of each other share one version: the scene from before the first.
    let kept = DrawingVersion::query()
        .filter(DrawingVersion::drawing_id.eq(drawing.id))
        .get()
        .await?;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].scene, drawing.scene);

    app.travel(6.minutes());
    app.put(&scene)
        .acting_as(&editor)
        .json(with("diamond"))
        .await
        .assert_ok();

    app.get(&versions).acting_as(&outsider).await.assert_not_found();
    app.get(&versions)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json_count_at("versions", 2)
        .assert_json_path("versions.0.reason", "autosave");

    let older = format!("{versions}/{}", kept[0].id);
    app.get(&older).acting_as(&outsider).await.assert_not_found();
    app.get(&older).acting_as(&viewer).await.assert_ok();

    let restore = format!("{older}/restore");
    app.post(&restore).acting_as(&outsider).await.assert_not_found();
    app.post(&restore).acting_as(&viewer).await.assert_forbidden();
    app.post(&restore).acting_as(&editor).await.assert_ok();

    // The original scene was empty, so restoring it deletes what was drawn since.
    let restored: serde_json::Value = serde_json::from_str(&Drawing::find_or_fail(drawing.id).await?.scene)?;
    assert!(
        restored["elements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["isDeleted"] == true)
    );

    // The scene the restore replaced is kept too, so the restore can be undone.
    let latest = DrawingVersion::query()
        .filter(DrawingVersion::drawing_id.eq(drawing.id))
        .order_by(DrawingVersion::id.desc())
        .first()
        .await?
        .unwrap();
    assert_eq!(latest.reason, VersionReason::Restore);
    assert!(latest.scene.contains("diamond"));

    Ok(())
}

#[laravel::test]
async fn saves_from_collaborators_merge_by_element_version(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let drawing = Drawing::create_in(&workspace, &owner, "Flow").await?;
    let url = format!("/drawings/{}/scene", drawing.id);
    let save = |elements: serde_json::Value| json!({ "scene": json!({ "elements": elements }).to_string() });

    app.put(&url)
        .acting_as(&owner)
        .json(save(json!([{ "id": "a", "version": 2, "versionNonce": 5 }])))
        .await
        .assert_ok();
    // A collaborator who has not seen `a` yet saves `b`, and an older copy of `c`'s edit arrives after the newer one.
    app.put(&url)
        .acting_as(&owner)
        .json(save(
            json!([{ "id": "b", "version": 1 }, { "id": "c", "version": 3, "isDeleted": true }]),
        ))
        .await
        .assert_ok();
    app.put(&url)
        .acting_as(&owner)
        .json(save(json!([{ "id": "a", "version": 1 }, { "id": "c", "version": 2 }])))
        .await
        .assert_ok();

    app.get(&url).acting_as(&owner).await.assert_ok();

    let scene: serde_json::Value = serde_json::from_str(&Drawing::find_or_fail(drawing.id).await?.scene)?;
    let version = |id: &str| {
        scene["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .map(|e| (e["version"].as_u64().unwrap(), e["isDeleted"] == true))
    };
    assert_eq!(version("a"), Some((2, false)));
    assert_eq!(version("b"), Some((1, false)));
    assert_eq!(version("c"), Some((3, true)));

    Ok(())
}

#[laravel::test]
async fn drawings_are_shared_with_people_outside_the_workspace(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let drawing = Drawing::create_in(&workspace, &owner, "Flow").await?;
    let editor = member(&workspace, Role::Editor).await?;
    let guest = User::factory().create().await?;
    let url = format!("/drawings/{}", drawing.id);

    app.get(&url).acting_as(&guest).await.assert_not_found();

    // Sharing takes an admin; a workspace editor can't invite anyone.
    app.post(format!("{url}/members"))
        .acting_as(&editor)
        .form([("email", guest.email.as_str()), ("role", "viewer")])
        .await
        .assert_forbidden();
    app.post(format!("{url}/members"))
        .acting_as(&owner)
        .form([("email", guest.email.as_str()), ("role", "viewer")])
        .await
        .assert_redirect();

    app.get(&url).acting_as(&guest).await.assert_ok();
    app.put(format!("{url}/scene"))
        .acting_as(&guest)
        .json(serde_json::json!({ "scene": r#"{"elements":[]}"# }))
        .await
        .assert_forbidden();
    app.get("/")
        .acting_as(&guest)
        .await
        .assert_inertia()
        .has_count("shared", 1)
        .equals("shared.0.name", "Flow")
        .equals("shared.0.kind", "drawing")
        .equals("shared.0.workspace", "Team");

    // The owner's own workspace documents never show up as shared.
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("shared", 0);

    // Shared with me is account-wide: an invite counts even when the person is already in that workspace.
    app.post(format!("{url}/members"))
        .acting_as(&owner)
        .form([("email", editor.email.as_str()), ("role", "editor")])
        .await
        .assert_redirect();
    app.get("/")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("shared", 1);

    Ok(())
}

#[laravel::test]
async fn saving_keeps_a_png_preview_for_the_list(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let drawing = Drawing::create_in(&workspace, &owner, "Flow").await?;
    let url = format!("/drawings/{}", drawing.id);
    let scene = r#"{"elements":[]}"#;
    // The 8-byte PNG signature plus one byte, base64-encoded.
    let png = "iVBORw0KGgoA";

    app.get(format!("{url}/preview"))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.put(format!("{url}/scene"))
        .acting_as(&owner)
        .json(serde_json::json!({ "scene": scene, "preview": "PHN2Zz48L3N2Zz4=" }))
        .await
        .assert_status(422);

    app.put(format!("{url}/scene"))
        .acting_as(&owner)
        .json(serde_json::json!({ "scene": scene, "preview": png }))
        .await
        .assert_ok();
    app.get(format!("{url}/preview"))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");

    let outsider = User::factory().create().await?;
    app.get(format!("{url}/preview"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn ai_tools_edit_drawings_within_the_tokens_permissions(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let workspace = Workspace::create_for(&owner, "Team").await?;
    let drawing = Drawing::create_in(&workspace, &owner, "Flow").await?;
    let (_, full) = ApiToken::issue(&owner, "full", SectionAccess::Edit, SectionAccess::Edit).await?;
    let (_, read_only) = ApiToken::issue(&owner, "read", SectionAccess::None, SectionAccess::View).await?;
    let broadcasts = broadcast::fake();

    let call = |name: &str, arguments: serde_json::Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let add = call(
        "add_drawing_elements",
        json!({ "drawing_id": drawing.id, "elements": [
            { "id": "start", "type": "rectangle", "x": 0, "y": 0, "label": "Order placed" },
            { "id": "pay", "type": "diamond", "x": 260, "y": 0, "label": "Paid?" },
            { "type": "arrow", "start_id": "start", "end_id": "pay" },
        ] }),
    );

    // A read-only token sees only the reading tools, and can't write.
    app.post("/mcp")
        .token(&read_only)
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_json_count_at("result.tools", 2);
    app.post("/mcp")
        .token(&read_only)
        .json(add.clone())
        .await
        .assert_json_path("result.isError", true);

    app.post("/mcp")
        .token(&full)
        .json(add)
        .await
        .assert_ok()
        .assert_json_missing_path("result.isError");
    assert_eq!(broadcasts.broadcast_named("scene.saved").len(), 1);

    let saved = Drawing::find_or_fail(drawing.id).await?;
    let scene: serde_json::Value = serde_json::from_str(&saved.scene)?;
    // Two shapes, their two labels, and the arrow.
    assert_eq!(scene["elements"].as_array().unwrap().len(), 5);

    app.post("/mcp")
        .token(&read_only)
        .json(call("get_drawing", json!({ "drawing_id": drawing.id })))
        .await
        .assert_ok()
        .assert_json_missing_path("result.isError");

    app.post("/mcp")
        .token(&full)
        .json(call(
            "delete_drawing_elements",
            json!({ "drawing_id": drawing.id, "ids": ["pay"] }),
        ))
        .await
        .assert_ok();
    let saved = Drawing::find_or_fail(drawing.id).await?;
    let scene: serde_json::Value = serde_json::from_str(&saved.scene)?;
    let live = scene["elements"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["isDeleted"] != true)
        .count();
    assert_eq!(live, 3);
    assert!(
        DrawingVersion::query()
            .filter(DrawingVersion::reason.eq(VersionReason::AiEdit))
            .exists()
            .await?
    );

    Ok(())
}

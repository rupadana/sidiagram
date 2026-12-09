use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, PreventRequestForgery};
use laravel::prelude::*;

use crate::http::handlers::{
    api_tokens, auth, current_workspaces, diagram_members, diagram_previews, diagram_states, diagram_version_restores,
    diagram_versions, diagrams, discover, drawing_members, drawing_previews, drawing_scenes, drawing_version_restores,
    drawing_versions, drawings, passwords, profile, workspace_members, workspaces,
};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/", discover::show);
        route.put("/current-workspace", current_workspaces::update);
        route.get("/diagrams", diagrams::index);
        route.post("/logout", auth::logout);

        route.post("/workspaces", workspaces::store);
        route.put("/workspaces/{workspace}", workspaces::update);
        route.delete("/workspaces/{workspace}", workspaces::destroy);

        route.get("/workspaces/{workspace}/members", workspace_members::index);
        route.post("/workspaces/{workspace}/members", workspace_members::store);
        route.put("/workspaces/{workspace}/members/{member}", workspace_members::update);
        route.delete("/workspaces/{workspace}/members/{member}", workspace_members::destroy);

        route.post("/workspaces/{workspace}/diagrams", diagrams::store);
        route.get("/diagrams/{diagram}", diagrams::show);
        route.put("/diagrams/{diagram}", diagrams::update);
        route.delete("/diagrams/{diagram}", diagrams::destroy);

        route.get("/diagrams/{diagram}/state", diagram_states::show);
        route.put("/diagrams/{diagram}/state", diagram_states::update);

        route.get("/diagrams/{diagram}/versions", diagram_versions::index);
        route.get("/diagrams/{diagram}/versions/{version}", diagram_versions::show);
        route.post(
            "/diagrams/{diagram}/versions/{version}/restore",
            diagram_version_restores::store,
        );

        route.get("/diagrams/{diagram}/preview", diagram_previews::show);
        route.put("/diagrams/{diagram}/preview", diagram_previews::update);
        route.post("/diagrams/{diagram}/members", diagram_members::store);
        route.put("/diagrams/{diagram}/members/{member}", diagram_members::update);
        route.delete("/diagrams/{diagram}/members/{member}", diagram_members::destroy);
        route.get("/drawings/{drawing}/preview", drawing_previews::show);
        route.post("/drawings/{drawing}/members", drawing_members::store);
        route.put("/drawings/{drawing}/members/{member}", drawing_members::update);
        route.delete("/drawings/{drawing}/members/{member}", drawing_members::destroy);

        route.get("/drawings", drawings::index);
        route.post("/workspaces/{workspace}/drawings", drawings::store);
        route.get("/drawings/{drawing}", drawings::show);
        route.put("/drawings/{drawing}", drawings::update);
        route.delete("/drawings/{drawing}", drawings::destroy);
        // Pasted images are embedded in the scene as data URLs.
        route.get("/drawings/{drawing}/scene", drawing_scenes::show);
        route
            .put("/drawings/{drawing}/scene", drawing_scenes::update)
            .middleware(LimitBody::megabytes(16));
        route.get("/drawings/{drawing}/versions", drawing_versions::index);
        route.get("/drawings/{drawing}/versions/{version}", drawing_versions::show);
        route.post(
            "/drawings/{drawing}/versions/{version}/restore",
            drawing_version_restores::store,
        );

        route.get("/settings/profile", profile::edit);
        route.put("/settings/profile", profile::update);
        route.put("/settings/password", passwords::update);
        route.get("/settings/tokens", api_tokens::index);
        route.post("/settings/tokens", api_tokens::store);
        route.put("/settings/tokens/{api_token}", api_tokens::update);
        route.delete("/settings/tokens/{api_token}", api_tokens::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

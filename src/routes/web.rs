use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{
    api_tokens, auth, dashboard, diagram_members, diagram_states, diagram_version_restores, diagram_versions, diagrams,
    workspace_members, workspaces,
};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/", dashboard::show);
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

        route.post("/diagrams/{diagram}/members", diagram_members::store);
        route.put("/diagrams/{diagram}/members/{member}", diagram_members::update);
        route.delete("/diagrams/{diagram}/members/{member}", diagram_members::destroy);

        route.get("/settings/tokens", api_tokens::index);
        route.post("/settings/tokens", api_tokens::store);
        route.delete("/settings/tokens/{token}", api_tokens::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

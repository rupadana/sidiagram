use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::services::ReverbClient;
use crate::models::{User, Workspace, WorkspaceMember};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let workspaces = match &user {
            Some(user) => workspaces_of(user).await?,
            None => json!(null),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user }),
            switcher => workspaces,
            reverb => laravel::config().section::<ReverbClient>().clone(),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

/// The workspace switcher: every workspace the user belongs to, and which one is active.
async fn workspaces_of(user: &User) -> laravel::Result<serde_json::Value> {
    let ids = WorkspaceMember::query()
        .filter(WorkspaceMember::user_id.eq(user.id))
        .pluck(WorkspaceMember::workspace_id)
        .await?;
    let all = Workspace::query()
        .filter(Workspace::id.is_in(ids))
        .order_by(Workspace::name)
        .get()
        .await?;
    let current = Workspace::current_for(user).await?;

    Ok(json!({
        "all": all.iter().map(|w| json!({ "id": w.id, "name": w.name })).collect::<Vec<_>>(),
        "current": current.map(|(workspace, member)| json!({
            "id": workspace.id,
            "name": workspace.name,
            "role": member.role,
        })),
    }))
}

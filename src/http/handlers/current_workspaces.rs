use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::discover;
use crate::models::{User, Workspace, WorkspacePolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentWorkspace {
    pub workspace_id: u64,
}

/// Switches the workspace every list in the app is scoped to.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<CurrentWorkspace>,
) -> laravel::Result<Redirect> {
    let workspace = Workspace::find(form.workspace_id).await?.or_abort(404)?;
    user.authorize(WorkspacePolicy::view, &workspace).await?;

    update!(user {
        current_workspace_id: Some(workspace.id)
    })
    .await?;

    Ok(redirect!(discover::show))
}

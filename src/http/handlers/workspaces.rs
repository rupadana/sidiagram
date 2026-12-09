use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::discover;
use crate::models::{User, Workspace, WorkspacePolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct WorkspaceForm {
    #[validate(required, max_length(100))]
    pub name: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<WorkspaceForm>,
) -> laravel::Result<Redirect> {
    let workspace = Workspace::create_for(&user, &form.name).await?;
    let mut user = user;
    update!(user {
        current_workspace_id: Some(workspace.id)
    })
    .await?;

    inertia::flash("toast", "Workspace created.")?;

    Ok(redirect!(discover::show))
}

pub async fn update(
    user: Authenticated<User>,
    mut workspace: Workspace,
    Valid(form): Valid<WorkspaceForm>,
) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::update, &workspace).await?;

    update!(workspace { name: form.name }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, workspace: Workspace) -> laravel::Result<Redirect> {
    user.authorize(WorkspacePolicy::delete, &workspace).await?;

    workspace.delete().await?;

    inertia::flash("toast", "Workspace deleted.")?;

    Ok(redirect!(discover::show))
}

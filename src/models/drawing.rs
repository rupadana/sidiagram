use laravel::auth::{Access, policy};
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Role, Section, User, VersionReason, Workspace, workspace::access};

/// An Excalidraw scene, stored as the JSON Excalidraw itself serializes.
#[model]
pub struct Drawing {
    pub id: u64,
    pub workspace_id: u64,
    pub created_by: u64,
    pub name: String,
    #[serde(skip)]
    pub scene: String,
    /// A small base64 PNG of the scene for the drawings list, rendered by the last editor who saved.
    #[serde(skip)]
    pub preview: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Drawing {
    pub async fn create_in(workspace: &Workspace, creator: &User, name: &str) -> laravel::Result<Self> {
        create!(Drawing {
            workspace_id: workspace.id,
            created_by: creator.id,
            name,
            scene: r#"{"elements":[]}"#,
        })
        .await
    }

    /// The higher of the user's workspace role and any role granted on this drawing directly.
    pub async fn role_of(&self, user: &User) -> laravel::Result<Option<Role>> {
        let workspace_role = Workspace::section_role(self.workspace_id, user, Section::Drawings).await?;

        let drawing_role = DrawingMember::query()
            .filter(DrawingMember::drawing_id.eq(self.id) & DrawingMember::user_id.eq(user.id))
            .value(DrawingMember::role)
            .await?;

        Ok(workspace_role.max(drawing_role))
    }
}

/// Someone invited to one drawing without joining its workspace.
#[model]
pub struct DrawingMember {
    pub id: u64,
    pub drawing_id: u64,
    pub user_id: u64,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A drawing's scene from before a change, so the change can be undone.
#[model]
pub struct DrawingVersion {
    pub id: u64,
    pub drawing_id: u64,
    pub user_id: Option<u64>,
    pub reason: VersionReason,
    pub scene: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct DrawingPolicy;

#[policy]
impl DrawingPolicy {
    pub async fn view(user: &User, drawing: &Drawing) -> laravel::Result<Access> {
        Ok(access(drawing.role_of(user).await?, Role::Viewer))
    }

    pub async fn update(user: &User, drawing: &Drawing) -> laravel::Result<Access> {
        Ok(access(drawing.role_of(user).await?, Role::Editor))
    }

    pub async fn share(user: &User, drawing: &Drawing) -> laravel::Result<Access> {
        Ok(access(drawing.role_of(user).await?, Role::Admin))
    }

    pub async fn delete(user: &User, drawing: &Drawing) -> laravel::Result<Access> {
        Ok(access(drawing.role_of(user).await?, Role::Admin))
    }
}

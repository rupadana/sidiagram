use laravel::auth::{Access, policy};
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Role, Section, User, Workspace, WorkspaceMember, workspace::access};
use crate::support::diagram_doc::{DiagramDoc, SAMPLE_DBML, SAMPLE_MERMAID};

#[model]
pub struct Diagram {
    pub id: u64,
    pub workspace_id: u64,
    pub created_by: u64,
    pub name: String,
    pub kind: DiagramKind,
    #[serde(skip)]
    pub state: String,
    /// A small base64 PNG of the canvas for the diagrams list, sent by the last editor who changed it.
    #[serde(skip)]
    pub preview: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Diagram {
    pub async fn create_in(
        workspace: &Workspace,
        creator: &User,
        name: &str,
        kind: DiagramKind,
    ) -> laravel::Result<Self> {
        let sample = match kind {
            DiagramKind::Dbml => SAMPLE_DBML,
            DiagramKind::Mermaid => SAMPLE_MERMAID,
        };
        let state = DiagramDoc::with_dbml(sample)?.state();

        let diagram = create!(Diagram {
            workspace_id: workspace.id,
            created_by: creator.id,
            name,
            kind,
            state,
        })
        .await?;

        create!(DiagramMember {
            diagram_id: diagram.id,
            user_id: creator.id,
            role: Role::Owner,
        })
        .await?;

        Ok(diagram)
    }

    /// The higher of the user's workspace role and any role granted on this diagram directly.
    pub async fn role_of(&self, user: &User) -> laravel::Result<Option<Role>> {
        let workspace_role = Workspace::section_role(self.workspace_id, user, Section::Diagrams).await?;

        let diagram_role = DiagramMember::query()
            .filter(DiagramMember::diagram_id.eq(self.id) & DiagramMember::user_id.eq(user.id))
            .value(DiagramMember::role)
            .await?;

        Ok(workspace_role.max(diagram_role))
    }

    /// Every diagram the user can open, through workspace membership or a direct share.
    pub async fn visible_to(user: &User) -> laravel::Result<Vec<Self>> {
        let workspace_ids: Vec<u64> = WorkspaceMember::query()
            .filter(WorkspaceMember::user_id.eq(user.id))
            .get()
            .await?
            .iter()
            .filter(|m| m.role_in(Section::Diagrams).is_some())
            .map(|m| m.workspace_id)
            .collect();

        let shared_ids = DiagramMember::query()
            .filter(DiagramMember::user_id.eq(user.id))
            .pluck(DiagramMember::diagram_id)
            .await?;

        Diagram::query()
            .filter(Diagram::workspace_id.is_in(workspace_ids) | Diagram::id.is_in(shared_ids))
            .order_by(Diagram::updated_at.desc())
            .get()
            .await
    }
}

#[model]
pub struct DiagramMember {
    pub id: u64,
    pub diagram_id: u64,
    pub user_id: u64,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A saved copy of a diagram's content that can be restored later.
#[model]
pub struct DiagramVersion {
    pub id: u64,
    pub diagram_id: u64,
    pub user_id: Option<u64>,
    pub reason: VersionReason,
    pub dbml: String,
    pub positions: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a diagram's source is written in. Both keep it in the same `Y.Text("dbml")`; only DBML diagrams have
/// a table canvas with positions, frames and notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum DiagramKind {
    #[default]
    Dbml,
    Mermaid,
}

/// Why a version was saved: a pause in editing, or right before an AI edit or a restore replaced the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum VersionReason {
    Autosave,
    AiEdit,
    Restore,
}

pub struct DiagramPolicy;

#[policy]
impl DiagramPolicy {
    pub async fn view(user: &User, diagram: &Diagram) -> laravel::Result<Access> {
        Ok(access(diagram.role_of(user).await?, Role::Viewer))
    }

    pub async fn update(user: &User, diagram: &Diagram) -> laravel::Result<Access> {
        Ok(access(diagram.role_of(user).await?, Role::Editor))
    }

    pub async fn share(user: &User, diagram: &Diagram) -> laravel::Result<Access> {
        Ok(access(diagram.role_of(user).await?, Role::Admin))
    }

    pub async fn delete(user: &User, diagram: &Diagram) -> laravel::Result<Access> {
        Ok(access(diagram.role_of(user).await?, Role::Admin))
    }
}

use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{User, WorkspaceMember};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Diagram,
    Drawing,
}

/// When a user last opened a diagram or drawing, for the Discover page.
#[model]
pub struct DocumentVisit {
    pub id: u64,
    pub user_id: u64,
    pub workspace_id: u64,
    pub kind: DocumentKind,
    pub document_id: u64,
    pub opened_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DocumentVisit {
    /// Remembers the visit and makes the document's workspace the active one, so a shared link lands the user in the right place.
    pub async fn record(user: &User, kind: DocumentKind, document_id: u64, workspace_id: u64) -> laravel::Result<()> {
        let member = WorkspaceMember::query()
            .filter(WorkspaceMember::workspace_id.eq(workspace_id) & WorkspaceMember::user_id.eq(user.id))
            .exists()
            .await?;
        if member && user.current_workspace_id != Some(workspace_id) {
            let mut user = user.clone();
            update!(user {
                current_workspace_id: Some(workspace_id)
            })
            .await?;
        }

        let existing = DocumentVisit::query()
            .filter(
                DocumentVisit::user_id.eq(user.id)
                    & DocumentVisit::kind.eq(kind)
                    & DocumentVisit::document_id.eq(document_id),
            )
            .first()
            .await?;

        match existing {
            Some(mut visit) => {
                update!(visit {
                    workspace_id,
                    opened_at: laravel::now()
                })
                .await?;
            }
            None => {
                create!(DocumentVisit {
                    user_id: user.id,
                    workspace_id,
                    kind,
                    document_id,
                    opened_at: laravel::now(),
                })
                .await?;
            }
        }

        Ok(())
    }
}

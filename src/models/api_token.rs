use laravel::model::{create, model, update};
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::{Section, SectionAccess, User};

#[model]
pub struct ApiToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ApiToken {
    /// Creates a token and returns it with the plain-text value, which is shown only once.
    pub async fn issue(
        user: &User,
        name: &str,
        diagrams_access: SectionAccess,
        drawings_access: SectionAccess,
    ) -> laravel::Result<(Self, String)> {
        let plain = format!("sdg_{}", str::random(40));

        let token = create!(ApiToken {
            user_id: user.id,
            name,
            token_hash: hash(&plain),
            diagrams_access,
            drawings_access,
        })
        .await?;

        Ok((token, plain))
    }

    /// The token and its owner, for a plain-text token presented to the API.
    pub async fn authenticate(plain: &str) -> laravel::Result<Option<(Self, User)>> {
        let Some(mut token) = ApiToken::first_where(ApiToken::token_hash.eq(hash(plain))).await? else {
            return Ok(None);
        };

        update!(token {
            last_used_at: laravel::now()
        })
        .await?;

        Ok(User::find(token.user_id).await?.map(|user| (token, user)))
    }

    /// Whether this token may read (or, with `write`, change) a section. The user's own role still applies on top.
    pub fn allows(&self, section: Section, write: bool) -> bool {
        let access = match section {
            Section::Diagrams => self.diagrams_access,
            Section::Drawings => self.drawings_access,
        };
        match access {
            SectionAccess::None => false,
            SectionAccess::View => !write,
            SectionAccess::Edit => true,
        }
    }
}

fn hash(plain: &str) -> String {
    hex::encode(Sha256::digest(plain))
}

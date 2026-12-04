use laravel::model::{create, model, update};
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct ApiToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ApiToken {
    /// Creates a token and returns it with the plain-text value, which is shown only once.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<(Self, String)> {
        let plain = format!("sdg_{}", str::random(40));

        let token = create!(ApiToken {
            user_id: user.id,
            name,
            token_hash: hash(&plain),
        })
        .await?;

        Ok((token, plain))
    }

    pub async fn user_for(plain: &str) -> laravel::Result<Option<User>> {
        let Some(mut token) = ApiToken::first_where(ApiToken::token_hash.eq(hash(plain))).await? else {
            return Ok(None);
        };

        update!(token {
            last_used_at: laravel::now()
        })
        .await?;

        User::find(token.user_id).await
    }
}

fn hash(plain: &str) -> String {
    hex::encode(Sha256::digest(plain))
}

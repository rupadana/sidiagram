use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ApiToken, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(100))]
    pub name: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::created_at.desc())
        .get()
        .await?;

    let mcp_url = format!("{}/mcp", laravel::config().app.url.trim_end_matches('/'));

    Ok(inertia::render(
        "Settings/Tokens",
        props! { tokens, "mcpUrl" => mcp_url },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewToken>,
) -> laravel::Result<Redirect> {
    let (_, plain) = ApiToken::issue(&user, &form.name).await?;

    inertia::flash("token", plain)?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, token: ApiToken) -> laravel::Result<Redirect> {
    laravel::abort_unless(token.user_id == user.id, 404)?;

    token.delete().await?;

    Ok(Redirect::back())
}

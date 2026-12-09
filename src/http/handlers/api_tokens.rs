use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use laravel::model::update;

use crate::models::{ApiToken, SectionAccess, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(100))]
    pub name: String,
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TokenAccess {
    pub diagrams_access: SectionAccess,
    pub drawings_access: SectionAccess,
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
    if form.diagrams_access == SectionAccess::None && form.drawings_access == SectionAccess::None {
        laravel::validation::invalid!(diagrams_access => "Give the token access to diagrams, drawings, or both.");
    }

    let (_, plain) = ApiToken::issue(&user, &form.name, form.diagrams_access, form.drawings_access).await?;

    inertia::flash("token", plain)?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut token: ApiToken,
    Valid(form): Valid<TokenAccess>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(token.user_id == user.id, 404)?;

    update!(token {
        diagrams_access: form.diagrams_access,
        drawings_access: form.drawings_access,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, token: ApiToken) -> laravel::Result<Redirect> {
    laravel::abort_unless(token.user_id == user.id, 404)?;

    token.delete().await?;

    Ok(Redirect::back())
}

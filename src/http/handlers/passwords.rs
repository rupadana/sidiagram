use laravel::hash::Password;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordForm {
    #[validate(required, current_password)]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<PasswordForm>,
) -> laravel::Result<Redirect> {
    update!(user {
        password: &form.password
    })
    .await?;

    inertia::flash("toast", "Password changed.")?;

    Ok(Redirect::back())
}

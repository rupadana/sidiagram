use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
}

pub async fn edit(Authenticated(_user): Authenticated<User>) -> Page {
    inertia::render("Settings/Profile", props! {})
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    update!(user {
        name: form.name,
        email: form.email
    })
    .await?;

    inertia::flash("toast", "Profile saved.")?;

    Ok(Redirect::back())
}

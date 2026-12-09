use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Drawing, DrawingMember, DrawingPolicy, Role, User};

#[laravel::input]
#[validate(authorize(DrawingPolicy::share, route("drawing")))]
pub struct NewShare {
    #[transform(lowercase)]
    #[validate(required, email, exists(User::email))]
    pub email: String,
    pub role: Role,
}

#[laravel::input]
#[validate(authorize(DrawingPolicy::share, route("drawing")))]
pub struct ShareRole {
    pub role: Role,
}

pub async fn store(drawing: Drawing, Valid(form): Valid<NewShare>) -> laravel::Result<Redirect> {
    not_owner(form.role)?;

    let invitee = User::first_where(User::email.eq(&form.email)).await?.or_abort(404)?;

    let existing = DrawingMember::query()
        .filter(DrawingMember::drawing_id.eq(drawing.id) & DrawingMember::user_id.eq(invitee.id))
        .exists()
        .await?;
    if existing {
        invalid!(email => "This user already has access to the drawing.");
    }

    create!(DrawingMember {
        drawing_id: drawing.id,
        user_id: invitee.id,
        role: form.role,
    })
    .await?;

    inertia::flash("toast", "Drawing shared.")?;

    Ok(Redirect::back())
}

pub async fn update(
    drawing: Drawing,
    Params((_, member_id)): Params<(u64, u64)>,
    Valid(form): Valid<ShareRole>,
) -> laravel::Result<Redirect> {
    not_owner(form.role)?;

    let mut member = find_share(&drawing, member_id).await?;
    update!(member { role: form.role }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    user: Authenticated<User>,
    drawing: Drawing,
    Params((_, member_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    user.authorize(DrawingPolicy::share, &drawing).await?;

    find_share(&drawing, member_id).await?.delete().await?;

    Ok(Redirect::back())
}

async fn find_share(drawing: &Drawing, id: u64) -> laravel::Result<DrawingMember> {
    DrawingMember::query()
        .filter(DrawingMember::id.eq(id) & DrawingMember::drawing_id.eq(drawing.id))
        .first_or_fail()
        .await
}

fn not_owner(role: Role) -> laravel::Result<()> {
    if role == Role::Owner {
        return Err(laravel::abort_with(403, "The owner role can't be shared."));
    }

    Ok(())
}

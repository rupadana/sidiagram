use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Diagram, DiagramMember, DiagramPolicy, Role, User};

#[laravel::input]
#[validate(authorize(DiagramPolicy::share, route("diagram")))]
pub struct NewShare {
    #[transform(lowercase)]
    #[validate(required, email, exists(User::email))]
    pub email: String,
    pub role: Role,
}

#[laravel::input]
#[validate(authorize(DiagramPolicy::share, route("diagram")))]
pub struct ShareRole {
    pub role: Role,
}

pub async fn store(diagram: Diagram, Valid(form): Valid<NewShare>) -> laravel::Result<Redirect> {
    guard_role(form.role)?;

    let invitee = User::first_where(User::email.eq(&form.email)).await?.or_abort(404)?;

    let existing = DiagramMember::query()
        .filter(DiagramMember::diagram_id.eq(diagram.id) & DiagramMember::user_id.eq(invitee.id))
        .first()
        .await?;

    if existing.is_some() {
        invalid!(email => "This user already has access to the diagram.");
    }

    create!(DiagramMember {
        diagram_id: diagram.id,
        user_id: invitee.id,
        role: form.role,
    })
    .await?;

    inertia::flash("toast", "Diagram shared.")?;

    Ok(Redirect::back())
}

pub async fn update(
    diagram: Diagram,
    Params((_, member_id)): Params<(u64, u64)>,
    Valid(form): Valid<ShareRole>,
) -> laravel::Result<Redirect> {
    guard_role(form.role)?;

    let mut member = find_share(&diagram, member_id).await?;
    guard_role(member.role)?;

    update!(member { role: form.role }).await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    user: Authenticated<User>,
    diagram: Diagram,
    Params((_, member_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    user.authorize(DiagramPolicy::share, &diagram).await?;

    let member = find_share(&diagram, member_id).await?;
    guard_role(member.role)?;

    member.delete().await?;

    Ok(Redirect::back())
}

async fn find_share(diagram: &Diagram, id: u64) -> laravel::Result<DiagramMember> {
    DiagramMember::query()
        .filter(DiagramMember::id.eq(id) & DiagramMember::diagram_id.eq(diagram.id))
        .first_or_fail()
        .await
}

/// Diagram shares grant at most admin; the creator's owner row stays put...
fn guard_role(role: Role) -> laravel::Result<()> {
    if role == Role::Owner {
        return Err(laravel::abort_with(403, "The owner role can't be shared or changed."));
    }

    Ok(())
}

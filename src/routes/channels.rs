use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Diagram, DiagramPolicy, User};

pub fn routes(channel: &mut Channels) {
    channel.presence("diagram.{diagram}", diagram);
}

async fn diagram(diagram: Diagram, user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if !user.can(DiagramPolicy::view, &diagram).await? {
        return Ok(None);
    }

    let editor = user.can(DiagramPolicy::update, &diagram).await?;

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name, "editor": editor }),
    )?))
}

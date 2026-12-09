use laravel::prelude::*;

use crate::models::{Drawing, DrawingPolicy, User};
use crate::support::preview;

pub async fn show(user: Authenticated<User>, drawing: Drawing) -> laravel::Result<Response> {
    user.authorize(DrawingPolicy::view, &drawing).await?;

    preview::response(drawing.preview)
}

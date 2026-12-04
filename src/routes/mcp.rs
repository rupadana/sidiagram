use laravel::prelude::*;

use crate::http::handlers::mcp;

pub fn routes(route: &mut Router) {
    route.post("/mcp", mcp::handle);
}

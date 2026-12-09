use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::prelude::*;

/// Only PNG bytes are ever stored and served back, so a preview can't carry markup or script.
pub fn is_png(base64: &str) -> bool {
    STANDARD
        .decode(base64)
        .is_ok_and(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
}

/// A list thumbnail. Its URL carries the document's `updated_at`, so the image can be cached for good.
pub fn response(preview: Option<String>) -> laravel::Result<Response> {
    let bytes = STANDARD
        .decode(preview.or_abort(404)?)
        .map_err(|_| laravel::abort(404))?;

    Ok(bytes.with_headers([
        ("content-type", "image/png"),
        ("cache-control", "private, max-age=31536000, immutable"),
        ("x-content-type-options", "nosniff"),
    ]))
}

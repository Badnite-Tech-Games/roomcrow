use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};

/// web-ui/dist is packed into the binary at build time (read from disk in debug builds).
#[derive(rust_embed::RustEmbed)]
#[folder = "../web-ui/dist"]
#[allow_missing = true]
struct Assets;

pub async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") || path.starts_with("ws/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    // Unknown paths fall back to the SPA so /display, /pair etc. resolve client-side.
    let (name, file) = match Assets::get(path).filter(|_| !path.is_empty()) {
        Some(f) => (path, f),
        None => match Assets::get("index.html") {
            Some(f) => ("index.html", f),
            None => return (StatusCode::NOT_FOUND, "web-ui derlenmemiş: cd web-ui && npm run build").into_response(),
        },
    };
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    let cache = if name.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    ([(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, cache.to_string())], file.data).into_response()
}

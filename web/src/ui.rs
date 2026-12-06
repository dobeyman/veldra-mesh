//! Fichiers de l'interface (`app/ui`), servis tels quels. Seule la page
//! principale est retouchée à la volée : une balise `<meta name="veldra-web">`
//! met l'interface en mode web (voir `app/ui/js/api.js`).

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::response::{IntoResponse, Response};
use http::{header, StatusCode};

/// Politique de contenu de l'interface : comme dans l'appli de bureau, aucun
/// script ni style en ligne, rien d'extérieur.
pub const CSP: &str = "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; \
     frame-src 'self'; style-src 'self'; script-src 'self'; worker-src 'self'; connect-src 'self'; \
     object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'";

pub const LOGIN_HTML: &str = include_str!("../assets/login.html");
pub const LOGIN_CSS: &str = include_str!("../assets/login.css");
pub const LOGIN_JS: &str = include_str!("../assets/login.js");

pub fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("txt") => "text/plain; charset=utf-8",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Chemin relatif sûr dans le dossier de l'interface.
fn relative(path: &str) -> Option<PathBuf> {
    let rel = path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let ok = !rel.contains("..")
        && !rel.contains('\\')
        && !rel.contains('%')
        && !rel.contains('\0')
        && rel
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'));
    ok.then(|| PathBuf::from(rel))
}

/// Page principale, en mode web.
pub fn index_html(raw: &str) -> String {
    raw.replacen(
        "<head>",
        "<head>\n    <meta name=\"veldra-web\" content=\"1\">",
        1,
    )
}

pub fn html_response(html: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
            (header::CONTENT_SECURITY_POLICY, CSP),
        ],
        html,
    )
        .into_response()
}

pub async fn serve(ui_dir: &Path, path: &str) -> Response {
    let Some(rel) = relative(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let full = ui_dir.join(&rel);
    let Ok(bytes) = tokio::fs::read(&full).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if rel == Path::new("index.html") {
        return html_response(index_html(&String::from_utf8_lossy(&bytes)));
    }
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        content_type(&full).parse().expect("type valide"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        "no-cache".parse().expect("valeur valide"),
    );
    if content_type(&full).starts_with("text/html") {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            CSP.parse().expect("valeur valide"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemins() {
        assert_eq!(relative("/"), Some(PathBuf::from("index.html")));
        assert_eq!(relative("/js/app.js"), Some(PathBuf::from("js/app.js")));
        assert_eq!(relative("/../secrets.json"), None);
        assert_eq!(relative("/js/%2e%2e/x"), None);
        assert_eq!(relative("/.git/config"), None);
        assert_eq!(relative("/js//app.js"), None);
    }

    #[test]
    fn mode_web() {
        let html = index_html("<html><head><title>x</title></head></html>");
        assert!(html.contains("<head>\n    <meta name=\"veldra-web\" content=\"1\"><title>"));
    }
}

//! Routes du service web.
//!
//! Sans session : page de connexion, `/healthz`, Torznab (clé API), point
//! interne du port redirigé (jeton, depuis la machine même) et fichiers des
//! plugins (iframes isolées, sans cookie). Tout le reste demande une session.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::{self, Auth, LoginError};
use crate::config::Config;
use crate::files::{Files, MAX_UPLOAD};
use crate::rpc::{Cx, Failure};
use crate::state::AppState;
use crate::{dispatch, portforward, torznab, ui};

pub struct Web {
    pub config: Arc<Config>,
    pub auth: Auth,
    pub files: Arc<Files>,
    pub state: &'static AppState,
}

impl Web {
    pub fn new(config: Arc<Config>) -> Self {
        let auth = Auth::new(
            if config.auth_disabled {
                None
            } else {
                config.password.as_deref()
            },
            config.secure_cookie,
        );
        let files = Arc::new(Files::new(config.work_dir.clone(), config.roots.clone()));
        if let Some(url) = &config.gluetun_url {
            portforward::start_polling(url.clone(), config.gluetun_apikey.clone());
        }
        Self {
            config,
            auth,
            files,
            // Une seule instance, pour toute la vie du service.
            state: Box::leak(Box::new(AppState::new())),
        }
    }
}

type Shared = Arc<Web>;

pub fn router(web: Shared) -> Router {
    let protected = Router::new()
        .route("/api/cmd/{name}", post(api_cmd))
        .route("/web/info", get(info))
        .route("/web/logout", post(logout))
        .route("/web/upload", post(upload))
        .route("/web/download/{token}", get(download))
        .route("/web/fs", get(fs_list))
        .route("/media/{*rest}", get(media))
        .route("/boutique/{*rest}", get(boutique))
        .fallback(ui_file)
        .layer(middleware::from_fn_with_state(
            Arc::clone(&web),
            require_session,
        ));
    Router::new()
        .route("/web/login", get(login_page).post(login))
        .route("/web/login.css", get(login_css))
        .route("/web/login.js", get(login_js))
        .route("/healthz", get(healthz))
        .route("/favicon.ico", get(favicon))
        .route("/torznab/api", get(torznab_api))
        .route("/torznab/dl/{id}/{sig}", get(torznab_download))
        .route("/internal/port-forward", post(port_forward))
        .route("/plugin/{*rest}", get(plugin))
        .merge(protected)
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .layer(middleware::from_fn(security_headers))
        .with_state(web)
}

fn json_error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

/// En-têtes de prudence sur toutes les réponses.
async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if !headers.contains_key(header::X_FRAME_OPTIONS) {
        headers.insert(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        );
    }
    response
}

/// Session obligatoire ; et pour tout ce qui change quelque chose,
/// l'en-tête `X-Veldra-Web: 1` (qu'un autre site ne peut pas ajouter).
async fn require_session(State(web): State<Shared>, request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let changes = !matches!(method, Method::GET | Method::HEAD);
    if changes
        && request
            .headers()
            .get("x-veldra-web")
            .map(HeaderValue::as_bytes)
            != Some(b"1")
    {
        return json_error(StatusCode::FORBIDDEN, "En-tête X-Veldra-Web manquant.");
    }
    let ok = web.auth.disabled()
        || auth::cookie_token(request.headers()).is_some_and(|t| web.auth.check(&t));
    if ok {
        return next.run(request).await;
    }
    let path = request.uri().path();
    let is_page = method == Method::GET
        && !path.starts_with("/api/")
        && !path.starts_with("/web/")
        && !path.starts_with("/media/")
        && !path.starts_with("/boutique/")
        && (path == "/" || path.ends_with(".html") || !path.contains('.'));
    if is_page {
        Redirect::to("/web/login").into_response()
    } else {
        json_error(
            StatusCode::UNAUTHORIZED,
            "Session expirée : reconnecte-toi.",
        )
    }
}

async fn ui_file(State(web): State<Shared>, request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    ui::serve(&web.config.ui_dir, request.uri().path()).await
}

// ── Connexion ───────────────────────────────────────────────────────────

async fn login_page(State(web): State<Shared>, headers: HeaderMap) -> Response {
    let logged =
        web.auth.disabled() || auth::cookie_token(&headers).is_some_and(|t| web.auth.check(&t));
    if logged {
        return Redirect::to("/").into_response();
    }
    ui::html_response(ui::LOGIN_HTML.to_owned())
}

async fn login_css() -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        ui::LOGIN_CSS,
    )
        .into_response()
}

async fn login_js() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        ui::LOGIN_JS,
    )
        .into_response()
}

#[derive(Deserialize)]
struct LoginForm {
    password: String,
}

async fn login(State(web): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    if headers.get("x-veldra-web").map(HeaderValue::as_bytes) != Some(b"1") {
        return json_error(StatusCode::FORBIDDEN, "En-tête X-Veldra-Web manquant.");
    }
    let Ok(form) = serde_json::from_slice::<LoginForm>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "Demande mal formée.");
    };
    match web.auth.login(&form.password) {
        Ok(token) => (
            [(header::SET_COOKIE, web.auth.set_cookie(&token))],
            Json(json!({ "ok": true })),
        )
            .into_response(),
        Err(LoginError::Wrong) => {
            // Ralentit les essais en série.
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            json_error(StatusCode::UNAUTHORIZED, "Mot de passe incorrect.")
        }
        Err(LoginError::TooMany) => json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Trop d'essais : réessaie dans un quart d'heure.",
        ),
    }
}

async fn logout(State(web): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(token) = auth::cookie_token(&headers) {
        web.auth.logout(&token);
    }
    (
        [(header::SET_COOKIE, web.auth.clear_cookie())],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

async fn info(State(web): State<Shared>) -> Response {
    Json(json!({
        "version": veldra_core::release::VERSION,
        "roots": web.files.roots(),
        "torznab": web.config.torznab_key.is_some(),
        "auth": !web.auth.disabled(),
    }))
    .into_response()
}

/// Icône de l'appli (celle des paquets de bureau).
async fn favicon() -> Response {
    const ICON: &[u8] = include_bytes!("../../app/src-tauri/icons/32x32.png");
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        ICON,
    )
        .into_response()
}

async fn healthz() -> Response {
    let state = tokio::task::spawn_blocking(|| crate::service::ServiceLink::new().status().state)
        .await
        .unwrap_or_default();
    Json(json!({ "web": "ok", "service": state })).into_response()
}

// ── Commandes ───────────────────────────────────────────────────────────

/// Les chemins du dossier de sortie, dans la réponse, deviennent le simple
/// nom du fichier : il arrive dans les téléchargements du navigateur.
fn tidy(value: Value, outbox: &std::path::Path) -> Value {
    let prefix = outbox.to_string_lossy().into_owned();
    match value {
        Value::String(s) if s.starts_with(&prefix) => {
            let name = s.rsplit(['/', '\\']).next().unwrap_or("").to_owned();
            Value::String(name)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(|v| tidy(v, outbox)).collect()),
        Value::Object(o) => {
            Value::Object(o.into_iter().map(|(k, v)| (k, tidy(v, outbox))).collect())
        }
        other => other,
    }
}

async fn api_cmd(
    State(web): State<Shared>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(reply) = torznab_settings(&name, &web.config, &headers) {
        return reply;
    }
    let args: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&body) {
            Ok(v @ Value::Object(_)) => v,
            Ok(Value::Null) => json!({}),
            _ => return json_error(StatusCode::BAD_REQUEST, "Arguments mal formés."),
        }
    };
    // Fichier ou dossier choisi dans le navigateur (voir app/ui/js/web.js).
    let picked = match args.get("__picked").and_then(Value::as_str) {
        None => None,
        Some(p) => match (!p.contains('\0'))
            .then(|| web.files.picked(std::path::Path::new(p)))
            .flatten()
        {
            Some(path) => Some(path),
            None => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "Ce chemin n'est pas dans les dossiers autorisés (VELDRA_WEB_ROOTS).",
                )
            }
        },
    };
    let request_id: String = auth::random_token().chars().take(24).collect();
    let outbox = web.files.outbox(&request_id);
    let app = tauri::AppHandle::new(tauri::Request {
        picked,
        outbox: Some(outbox.clone()),
        ..tauri::Request::default()
    });
    let cx = Cx {
        state: web.state,
        app: app.clone(),
    };
    let reply = dispatch::dispatch(&name, args, &cx).await;
    let saved: Vec<PathBuf> = app
        .request()
        .saved
        .lock()
        .map(|mut v| v.drain(..).collect())
        .unwrap_or_default();
    let offers: Vec<_> = saved
        .into_iter()
        .filter(|p| p.is_file())
        .map(|p| web.files.offer(p))
        .collect();
    match reply {
        Ok(value) => {
            Json(json!({ "ok": tidy(value, &outbox), "downloads": offers })).into_response()
        }
        Err(Failure::Unknown) => {
            json_error(StatusCode::NOT_FOUND, format!("Commande inconnue : {name}"))
        }
        Err(Failure::BadArgs(m) | Failure::Command(m)) => json_error(StatusCode::BAD_REQUEST, m),
    }
}

// ── Fichiers ────────────────────────────────────────────────────────────

async fn upload(
    State(web): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
    body: Bytes,
) -> Response {
    let name = q.get("name").map(String::as_str).unwrap_or("fichier");
    if body.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "Fichier vide.");
    }
    let files = Arc::clone(&web.files);
    let name = name.to_owned();
    match tokio::task::spawn_blocking(move || files.store_upload(&name, &body)).await {
        Ok(Ok(path)) => Json(json!({ "path": path })).into_response(),
        _ => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Impossible d'enregistrer le fichier.",
        ),
    }
}

async fn download(State(web): State<Shared>, Path(token): Path<String>) -> Response {
    let Some(path) = web.files.download(&token) else {
        return json_error(StatusCode::NOT_FOUND, "Fichier expiré ou introuvable.");
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return json_error(StatusCode::NOT_FOUND, "Fichier introuvable.");
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "fichier".into());
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_ ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = form_urlencoded::byte_serialize(name.as_bytes()).collect();
    let disposition = format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{}",
        encoded.replace('+', "%20")
    );
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        bytes,
    )
        .into_response()
}

async fn fs_list(State(web): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Response {
    let files = Arc::clone(&web.files);
    let with_files = q.get("files").is_some_and(|v| v == "1");
    let path = q.get("path").cloned();
    match tokio::task::spawn_blocking(move || files.list(path.as_deref(), with_files)).await {
        Ok(Ok(listing)) => Json(listing).into_response(),
        Ok(Err(e)) => json_error(StatusCode::BAD_REQUEST, e),
        Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne."),
    }
}

// ── Médias, Boutique, plugins (mêmes réponses que dans l'appli) ─────────

type Responder = fn(&http::Request<Vec<u8>>) -> http::Response<Vec<u8>>;

async fn relay_file(responder: Responder, rest: String, headers: HeaderMap) -> Response {
    let Ok(mut builder) = http::Request::builder()
        .method(Method::GET)
        .uri(format!("/{rest}"))
        .body(Vec::new())
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(range) = headers.get(header::RANGE) {
        builder.headers_mut().insert(header::RANGE, range.clone());
    }
    match tokio::task::spawn_blocking(move || responder(&builder)).await {
        Ok(response) => response.map(Body::from).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn media(Path(rest): Path<String>, headers: HeaderMap) -> Response {
    relay_file(crate::media::respond, rest, headers).await
}

async fn boutique(Path(rest): Path<String>, headers: HeaderMap) -> Response {
    relay_file(crate::boutique::respond, rest, headers).await
}

/// Politique de contenu d'une page de plugin, servie ici sous `/plugin/` :
/// la source « du plugin » de l'appli de bureau (`plugin:`) devient ce
/// chemin. Le reste (pas de réseau sans la permission Internet…) ne change pas.
fn plugin_csp_for_web(csp: &str, base: &str) -> String {
    csp.replace(
        "plugin: http://plugin.localhost",
        &format!("{base}/plugin/"),
    )
}

async fn plugin(
    State(web): State<Shared>,
    Path(rest): Path<String>,
    headers: HeaderMap,
) -> Response {
    let base = base_url(&web.config, &headers);
    let mut response = relay_file(crate::plugins::respond, rest, headers).await;
    let fixed = response
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .and_then(|v| v.to_str().ok())
        .map(|csp| plugin_csp_for_web(csp, &base))
        .and_then(|csp| HeaderValue::from_str(&csp).ok());
    if let Some(csp) = fixed {
        response
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, csp);
    }
    response
}

// ── Torznab ─────────────────────────────────────────────────────────────

/// Réglages › Torznab, en version web : l'adresse et la clé du Torznab de
/// veldra-web, celui que Prowlarr utilise (celui du service n'est pas joint
/// depuis l'extérieur du conteneur). La clé se change dans le `.env`, et
/// l'ouverture au réseau local est sans objet : veldra-web y est déjà.
fn torznab_settings(name: &str, config: &Config, headers: &HeaderMap) -> Option<Response> {
    let refuse = |m: &str| Some(json_error(StatusCode::BAD_REQUEST, m));
    match name {
        "torznab_get" => match &config.torznab_key {
            None => {
                refuse("Torznab désactivé : définis VELDRA_TORZNAB_KEY dans le .env du serveur.")
            }
            Some(key) => Some(
                Json(json!({
                    "ok": {
                        "key": key,
                        "url": format!("{}/torznab", base_url(config, headers)),
                        "api_path": "/api",
                        "lan": false,
                        "lan_open": false,
                        "lan_urls": [],
                        "lan_error": Value::Null,
                    },
                    "downloads": [],
                }))
                .into_response(),
            ),
        },
        "torznab_renew_key" => refuse(
            "Dans la version web, la clé se change dans le .env du serveur \
             (VELDRA_TORZNAB_KEY), puis « docker compose up -d ».",
        ),
        "torznab_set_lan" => refuse(
            "Dans la version web, Torznab est déjà servi par veldra-web : \
             rien à ouvrir au réseau local.",
        ),
        _ => None,
    }
}

/// Adresse de veldra-web vue par Prowlarr : réglée, ou d'après la requête.
fn base_url(config: &Config, headers: &HeaderMap) -> String {
    if let Some(url) = &config.public_url {
        return url.clone();
    }
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let host = get("x-forwarded-host")
        .or_else(|| get("host"))
        .filter(|h| {
            h.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        })
        .unwrap_or_else(|| config.listen.to_string());
    let scheme = get("x-forwarded-proto")
        .filter(|s| s == "https" || s == "http")
        .unwrap_or_else(|| "http".into());
    format!("{scheme}://{host}")
}

fn xml(status: StatusCode, body: String, rss: bool) -> Response {
    let kind = if rss {
        "application/rss+xml; charset=utf-8"
    } else {
        "application/xml; charset=utf-8"
    };
    (status, [(header::CONTENT_TYPE, kind)], body).into_response()
}

async fn torznab_api(
    State(web): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(key) = web.config.torznab_key.as_deref() else {
        return xml(
            StatusCode::NOT_FOUND,
            torznab::error(910, "Torznab désactivé (VELDRA_TORZNAB_KEY)"),
            false,
        );
    };
    let given = q.get("apikey").map(String::as_str).unwrap_or("");
    if !auth::same_secret(given, key) {
        return xml(
            StatusCode::UNAUTHORIZED,
            torznab::error(100, "Clé API incorrecte"),
            false,
        );
    }
    let base = base_url(&web.config, &headers);
    let t = q.get("t").map(String::as_str).unwrap_or("");
    if t == "caps" {
        return xml(StatusCode::OK, torznab::caps(&base), false);
    }
    let Some(mode) = torznab::mode(t) else {
        return xml(
            StatusCode::BAD_REQUEST,
            torznab::error(202, "Fonction inconnue"),
            false,
        );
    };
    let search = torznab::Search::from_params(&q, mode);
    match torznab::search(&search, web.config.torznab_remote).await {
        Ok(items) => xml(
            StatusCode::OK,
            torznab::feed(&base, key, &items, search.offset),
            true,
        ),
        Err(e) => xml(
            StatusCode::OK,
            torznab::error(900, &format!("Veldra : {e}")),
            false,
        ),
    }
}

async fn torznab_download(
    State(web): State<Shared>,
    Path((id, sig)): Path<(String, String)>,
) -> Response {
    let Some(key) = web.config.torznab_key.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match torznab::magnet_of(key, &id, &sig).await {
        Ok(magnet) => match HeaderValue::from_str(&magnet) {
            Ok(location) => (StatusCode::FOUND, [(header::LOCATION, location)]).into_response(),
            Err(_) => StatusCode::BAD_GATEWAY.into_response(),
        },
        Err((code, message)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY),
            message,
        )
            .into_response(),
    }
}

// ── Port redirigé (poussé par gluetun) ──────────────────────────────────

async fn port_forward(
    State(web): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(token) = web.config.pf_token.as_deref() else {
        return json_error(StatusCode::NOT_FOUND, "Point désactivé (VELDRA_PF_TOKEN).");
    };
    if !peer.ip().is_loopback() {
        return json_error(
            StatusCode::FORBIDDEN,
            "Réservé à la machine même (gluetun).",
        );
    }
    let given = headers
        .get("x-veldra-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !auth::same_secret(given, token) {
        return json_error(StatusCode::FORBIDDEN, "Jeton incorrect.");
    }
    let Some(port) = q.get("port").and_then(|p| portforward::parse_port(p)) else {
        return json_error(StatusCode::BAD_REQUEST, "Port manquant (?port=…).");
    };
    match portforward::apply(port).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => json_error(StatusCode::BAD_GATEWAY, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    fn test_web() -> Shared {
        let dir = std::env::temp_dir().join(format!("veldra-web-route-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = Config {
            listen: "127.0.0.1:8080".parse().unwrap(),
            password: Some("mot-de-passe-essai".into()),
            auth_disabled: false,
            secure_cookie: false,
            ui_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/ui"),
            roots: vec![dir.clone()],
            work_dir: dir.join("work"),
            torznab_key: Some("cle-torznab-de-test-123".into()),
            torznab_remote: false,
            public_url: None,
            pf_token: None,
            download_dir: None,
            gluetun_url: None,
            gluetun_apikey: None,
            updates_off: false,
        };
        Arc::new(Web::new(Arc::new(config)))
    }

    async fn send(web: &Shared, request: http::Request<Body>) -> Response {
        router(Arc::clone(web)).oneshot(request).await.unwrap()
    }

    fn get(uri: &str, cookie: Option<&str>) -> http::Request<Body> {
        let mut b = http::Request::get(uri);
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        b.body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn parcours_de_connexion() {
        let web = test_web();
        // Sans session : page de connexion, et refus des commandes.
        let r = send(&web, get("/", None)).await;
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
        assert_eq!(r.headers()[header::LOCATION], "/web/login");
        let r = send(
            &web,
            http::Request::post("/api/cmd/settings_get")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(
            r.status(),
            StatusCode::FORBIDDEN,
            "en-tête X-Veldra-Web exigé"
        );
        let r = send(
            &web,
            http::Request::post("/api/cmd/settings_get")
                .header("x-veldra-web", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        // Connexion.
        let login = |password: &str| {
            http::Request::post("/web/login")
                .header("x-veldra-web", "1")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!("{{\"password\":\"{password}\"}}")))
                .unwrap()
        };
        let r = send(&web, login("faux")).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let r = send(&web, login("mot-de-passe-essai")).await;
        assert_eq!(r.status(), StatusCode::OK);
        let cookie = r.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        assert!(cookie.starts_with("veldra_web="));
        // Avec session : l'interface, en mode web, avec sa politique de contenu.
        let r = send(&web, get("/", Some(&cookie))).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert!(r.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("name=\"veldra-web\""));
        let r = send(&web, get("/web/info", Some(&cookie))).await;
        assert_eq!(r.status(), StatusCode::OK);
        let r = send(&web, get("/js/../../Cargo.toml", Some(&cookie))).await;
        assert_eq!(r.status(), StatusCode::NOT_FOUND);
        let r = send(&web, get("/js/web.js", Some(&cookie))).await;
        assert_eq!(
            r.headers()[header::CONTENT_TYPE],
            "text/javascript; charset=utf-8"
        );
        // Chemin choisi hors des dossiers autorisés : refusé.
        let r = send(
            &web,
            http::Request::post("/api/cmd/pick_folder")
                .header("x-veldra-web", "1")
                .header(header::COOKIE, &cookie)
                .body(Body::from("{\"__picked\":\"/etc\"}"))
                .unwrap(),
        )
        .await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        // Déconnexion.
        let r = send(
            &web,
            http::Request::post("/web/logout")
                .header("x-veldra-web", "1")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(r.status(), StatusCode::OK);
        let r = send(&web, get("/web/info", Some(&cookie))).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn torznab_protege_par_cle() {
        let web = test_web();
        let r = send(&web, get("/torznab/api?t=caps&apikey=faux", None)).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let r = send(
            &web,
            get("/torznab/api?t=caps&apikey=cle-torznab-de-test-123", None),
        )
        .await;
        assert_eq!(r.status(), StatusCode::OK);
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(String::from_utf8_lossy(&body).contains("<caps>"));
        let r = send(
            &web,
            get("/torznab/dl/0123456789abcdef0123456789abcdef/00", None),
        )
        .await;
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        let r = send(&web, get("/favicon.ico", None)).await;
        assert_eq!(r.status(), StatusCode::OK);
    }

    #[test]
    fn politique_des_plugins() {
        let closed = crate::plugins::page_csp(false);
        let web = plugin_csp_for_web(&closed, "http://serveur:8080");
        assert!(web.contains("script-src http://serveur:8080/plugin/;"));
        assert!(web.contains("connect-src 'none'"), "toujours sans réseau");
        assert!(!web.contains("plugin.localhost"));
    }

    #[test]
    fn chemins_de_sortie_masques() {
        let outbox = std::path::Path::new("/data/web/sortie/abc");
        let v = json!({"state": "enregistre", "path": "/data/web/sortie/abc/film.torrent", "n": 3});
        let t = tidy(v, outbox);
        assert_eq!(t["path"], "film.torrent");
        assert_eq!(t["n"], 3);
        assert_eq!(tidy(json!("/autre/chemin"), outbox), json!("/autre/chemin"));
    }

    #[tokio::test]
    async fn reglages_torznab_version_web() {
        let web = test_web();
        let r = send(
            &web,
            http::Request::post("/web/login")
                .header("x-veldra-web", "1")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{\"password\":\"mot-de-passe-essai\"}"))
                .unwrap(),
        )
        .await;
        assert_eq!(r.status(), StatusCode::OK);
        let cookie = r.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let cmd = |name: &str| {
            http::Request::post(format!("/api/cmd/{name}"))
                .header("x-veldra-web", "1")
                .header(header::COOKIE, &cookie)
                .header(header::HOST, "veldra.exemple.fr")
                .header("x-forwarded-proto", "https")
                .body(Body::empty())
                .unwrap()
        };
        // L'adresse et la clé du Torznab de veldra-web, pas celles du service.
        let r = send(&web, cmd("torznab_get")).await;
        assert_eq!(r.status(), StatusCode::OK);
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        let reply: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(reply["ok"]["url"], "https://veldra.exemple.fr/torznab");
        assert_eq!(reply["ok"]["api_path"], "/api");
        assert_eq!(reply["ok"]["key"], "cle-torznab-de-test-123");
        assert_eq!(reply["ok"]["lan_open"], false);
        // Clé et réseau local : réglés ailleurs en version web.
        let r = send(&web, cmd("torznab_renew_key")).await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        let r = send(&web, cmd("torznab_set_lan")).await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        // Sans session : refusé comme toute commande.
        let r = send(
            &web,
            http::Request::post("/api/cmd/torznab_get")
                .header("x-veldra-web", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }
}

//! veldra-web : Veldra Mesh dans un navigateur, et un point Torznab pour
//! Prowlarr, Sonarr et Radarr.
//!
//! Il tourne à côté de `veldrad` (même machine, ou même espace réseau
//! Docker, par exemple derrière gluetun) et lui parle par son API locale
//! (127.0.0.1:47811, jeton dans le dossier de données partagé).
//!
//! L'interface est celle de l'appli de bureau (`app/ui`), servie telle
//! quelle avec un mode web (`app/ui/js/web.js`). Ses commandes sont celles de
//! l'appli de bureau (`app/src-tauri/src`), compilées ici sans modification
//! grâce à deux petits crates qui remplacent Tauri (`web/shims`). Seules
//! quelques commandes propres au bureau ont une version web (`overrides`).

// Commandes de l'appli de bureau, compilées telles quelles. Les noms
// `crate::…` qu'elles utilisent existent donc aussi ici.
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/account.rs"]
mod account;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/backup.rs"]
mod backup;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/boutique.rs"]
mod boutique;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/commands.rs"]
mod commands;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/creator.rs"]
mod creator;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/firewall.rs"]
mod firewall;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/home.rs"]
mod home;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/keycheck.rs"]
mod keycheck;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/media.rs"]
mod media;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/messaging.rs"]
mod messaging;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/offline_catalogue.rs"]
mod offline_catalogue;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/plugins.rs"]
mod plugins;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/proxy.rs"]
mod proxy;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/seedbox.rs"]
mod seedbox;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/serveur.rs"]
mod serveur;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/state.rs"]
mod state;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/system.rs"]
mod system;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/torrent_file.rs"]
mod torrent_file;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/trackers.rs"]
mod trackers;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/tv.rs"]
mod tv;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/update_prompt.rs"]
mod update_prompt;
#[allow(dead_code, unused_imports)]
#[path = "../../app/src-tauri/src/weather.rs"]
mod weather;

// Ce que ces commandes attendent de l'appli de bureau, version serveur.
mod service;

/// Relance de la fenêtre (`app_restart`) : sans objet ici.
mod instance {
    pub const RESTARTING: &str = "VELDRA_RELANCE";
}

/// Bandes-annonces : le navigateur les ouvre lui-même (voir `overrides`).
mod trailer {
    pub fn open(_url: &str) -> crate::commands::CommandResult<()> {
        Ok(())
    }
}

// Le service web.
mod auth;
mod config;
#[rustfmt::skip]
mod dispatch;
mod files;
mod overrides;
mod portforward;
mod rpc;
mod server;
mod torznab;
mod ui;
mod xml;

use std::sync::Arc;
use std::time::Duration;

use config::Config;

fn main() -> std::process::ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("run") => {}
        Some("--version" | "version") => {
            println!("veldra-web {}", veldra_core::release::VERSION);
            return std::process::ExitCode::SUCCESS;
        }
        Some("healthcheck") => return healthcheck(),
        Some(other) => {
            eprintln!("commande inconnue : {other} (run, version, healthcheck)");
            return std::process::ExitCode::from(2);
        }
    }
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("veldra-web : {e}");
            return std::process::ExitCode::from(2);
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("veldra-web")
        .build()
        .expect("runtime tokio");
    match runtime.block_on(run(config)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("veldra-web : {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run(config: Config) -> std::io::Result<()> {
    let config = Arc::new(config);
    config.describe();
    let web = Arc::new(server::Web::new(Arc::clone(&config)));
    files::start_cleanup(Arc::clone(&web.files));
    // Réglages imposés par l'environnement (dossier de téléchargement,
    // mises à jour), appliqués dès que le service répond.
    tokio::spawn(apply_startup_settings(Arc::clone(&config)));
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    eprintln!("veldra-web : à l'écoute sur http://{}", config.listen);
    axum::serve(
        listener,
        server::router(web).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = term => {}
    }
    eprintln!("veldra-web : arrêt");
}

/// Réglages imposés par l'environnement, appliqués dès que le service
/// répond : dossier de téléchargement, mises à jour désactivées.
async fn apply_startup_settings(config: Arc<Config>) {
    if config.download_dir.is_none() && !config.updates_off {
        return;
    }
    let mut settings = None;
    for _ in 0..360 {
        match proxy::service("GET", "/v1/settings".into(), None).await {
            Ok(s) => {
                settings = Some(s);
                break;
            }
            Err(_) => tokio::time::sleep(Duration::from_secs(5)).await,
        }
    }
    let Some(mut settings) = settings else {
        return;
    };
    if let Some(dir) = &config.download_dir {
        let wanted = dir.to_string_lossy().into_owned();
        if settings["download_dir"].as_str() != Some(wanted.as_str()) {
            settings["download_dir"] = serde_json::Value::String(wanted.clone());
            match proxy::service("PUT", "/v1/settings".into(), Some(settings)).await {
                Ok(_) => eprintln!("veldra-web : dossier de téléchargement réglé sur {wanted}"),
                Err(e) => eprintln!("veldra-web : dossier de téléchargement non réglé ({e})"),
            }
        }
    }
    if config.updates_off {
        let current = proxy::maj_status().await.ok();
        let source = current
            .as_ref()
            .and_then(|s| s["source"].as_str())
            .unwrap_or_default();
        if source != "aucune" {
            match proxy::maj_set_source("aucune".into()).await {
                Ok(_) => eprintln!(
                    "veldra-web : mises à jour du service désactivées (VELDRA_UPDATES=off)"
                ),
                Err(e) => eprintln!("veldra-web : mises à jour non désactivées ({e})"),
            }
        }
    }
}

/// `veldra-web healthcheck` : pour le HEALTHCHECK de Docker.
fn healthcheck() -> std::process::ExitCode {
    let addr = std::env::var("VELDRA_WEB_LISTEN").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let port = addr.rsplit(':').next().unwrap_or("8080");
    let target = format!("127.0.0.1:{port}");
    let ok = (|| -> std::io::Result<bool> {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect_timeout(
            &target.parse().map_err(std::io::Error::other)?,
            Duration::from_secs(3),
        )?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut buf = String::new();
        s.read_to_string(&mut buf)?;
        Ok(buf.starts_with("HTTP/1.1 200") || buf.starts_with("HTTP/1.0 200"))
    })()
    .unwrap_or(false);
    if ok {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}

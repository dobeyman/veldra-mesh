//! Port redirigé par le VPN → port torrent de Veldra.
//!
//! Avec gluetun et un fournisseur qui redirige un port (ProtonVPN, PIA…),
//! ce port change parfois à la reconnexion. Deux façons de le suivre :
//!
//! - veldra-web interroge le serveur de contrôle de gluetun
//!   (`VELDRA_GLUETUN_URL`, `GET /v1/portforward`) chaque minute ;
//! - ou gluetun le pousse lui-même (`VPN_PORT_FORWARDING_UP_COMMAND`) vers
//!   `POST /internal/port-forward?port=…`, avec l'en-tête `X-Veldra-Token`.
//!
//! Le port sert au moteur torrent (TCP et uTP sur UDP), qui reçoit alors des
//! pairs entrants. Le service relit ses ports au démarrage : on change le
//! réglage puis on le relance (Docker le redémarre aussitôt).

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

use crate::proxy::service;

/// Dernier port appliqué, pour ne pas relancer le service pour rien.
static APPLIED: Mutex<Option<u16>> = Mutex::new(None);
/// Une seule application à la fois.
static RUNNING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const POLL_EVERY: Duration = Duration::from_secs(60);

/// Applique le port redirigé au moteur torrent de Veldra.
pub async fn apply(port: u16) -> Result<Value, String> {
    if port < 1024 {
        return Err(format!("port {port} refusé (au moins 1024)"));
    }
    let _one = RUNNING.lock().await;
    let mut settings = service("GET", "/v1/settings".into(), None).await?;
    let net = &settings["network"];
    if net["torrent_port"].as_u64() == Some(u64::from(port)) {
        let first = APPLIED.lock().unwrap_or_else(|e| e.into_inner()).replace(port) != Some(port);
        if first {
            eprintln!("veldra-web : port redirigé {port} déjà appliqué au moteur torrent");
        }
        return Ok(json!({ "port": port, "changed": false }));
    }
    for (name, label) in [("fiche_port", "fiches"), ("dht_port", "DHT")] {
        if net[name].as_u64() == Some(u64::from(port)) {
            return Err(format!(
                "le port redirigé {port} est déjà le port {label} de Veldra : change-le dans Réglages › Réseau"
            ));
        }
    }
    settings["network"]["torrent_port"] = json!(port);
    let saved = service("PUT", "/v1/settings".into(), Some(settings)).await?;
    if saved["network"]["torrent_port"].as_u64() != Some(u64::from(port)) {
        return Err(format!("le service a refusé le port {port}"));
    }
    // Le service relit ses ports au démarrage : Docker (ou systemd) le relance.
    let _ = service("POST", "/v1/restart".into(), None).await;
    *APPLIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(port);
    eprintln!("veldra-web : port redirigé {port} appliqué au moteur torrent (service relancé)");
    Ok(json!({ "port": port, "changed": true }))
}

/// Premier port d'une liste « 45678 » ou « 45678,45679 ».
pub fn parse_port(text: &str) -> Option<u16> {
    text.split(',')
        .next()?
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 0)
}

/// Port redirigé selon le serveur de contrôle de gluetun.
async fn gluetun_port(
    client: &reqwest::Client,
    base: &str,
    apikey: Option<&str>,
) -> Result<Option<u16>, String> {
    let mut request = client.get(format!("{base}/v1/portforward"));
    if let Some(key) = apikey {
        request = request.header("X-API-Key", key);
    }
    let response = request.send().await.map_err(|e| e.to_string())?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("gluetun refuse l'accès : vérifie VELDRA_GLUETUN_APIKEY et le rôle du serveur de contrôle".into());
    }
    if !response.status().is_success() {
        return Err(format!("gluetun répond {}", response.status()));
    }
    let raw = response.bytes().await.map_err(|e| e.to_string())?;
    let body: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    Ok(body["port"]
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p > 0))
}

/// Suit le port redirigé par gluetun, si `VELDRA_GLUETUN_URL` est défini.
pub fn start_polling(base: String, apikey: Option<String>) {
    tokio::spawn(async move {
        let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
        else {
            return;
        };
        let mut last_error = String::new();
        loop {
            match gluetun_port(&client, &base, apikey.as_deref()).await {
                Ok(Some(port)) => {
                    let known = *APPLIED.lock().unwrap_or_else(|e| e.into_inner());
                    if known != Some(port) {
                        if let Err(e) = apply(port).await {
                            if e != last_error {
                                eprintln!("veldra-web : port redirigé : {e}");
                                last_error = e;
                            }
                        } else {
                            last_error.clear();
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    if e != last_error {
                        eprintln!("veldra-web : port redirigé : {e}");
                        last_error = e;
                    }
                }
            }
            tokio::time::sleep(POLL_EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_du_port() {
        assert_eq!(parse_port("45678"), Some(45678));
        assert_eq!(parse_port(" 45678,45679"), Some(45678));
        assert_eq!(parse_port("0"), None);
        assert_eq!(parse_port("x"), None);
        assert_eq!(parse_port("70000"), None);
    }
}

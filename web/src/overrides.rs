//! Commandes propres au bureau, en version web. Elles remplacent celles de
//! l'appli de bureau du même nom (voir `web/tools/gen_dispatch.py`) ; le
//! navigateur fait le reste (`app/ui/js/web.js`) : plein écran, ouverture
//! de liens, rechargement de la page.

#![allow(unused_variables)]

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::commands::CommandResult;
use crate::proxy::service;

/// Plein écran : géré par le navigateur.
#[tauri::command]
pub fn fullscreen_mode(on: bool) {}

#[tauri::command]
pub fn fullscreen_enter() {}

#[tauri::command]
pub fn fullscreen_leave() {}

/// L'assistant ouvre une fenêtre de l'appli de bureau : ici, la clé se colle
/// à la main dans le champ.
#[tauri::command]
pub async fn key_helper_open(
    provider: String,
    texts: BTreeMap<String, String>,
) -> CommandResult<()> {
    Err(
        "Dans la version web, crée la clé sur le site du service puis colle-la dans le champ."
            .into(),
    )
}

/// Bande-annonce : on renvoie l'adresse, que le navigateur ouvre.
#[tauri::command]
pub async fn trailer_open(id: String, lang: String) -> CommandResult<Value> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Fiche introuvable.".into());
    }
    let lang = if lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_lowercase()) {
        lang
    } else {
        "fr".into()
    };
    let reply = service(
        "GET",
        format!("/v1/catalogue/bande-annonce/{id}?langue={lang}"),
        None,
    )
    .await?;
    let url = reply["url"].as_str().unwrap_or_default().to_owned();
    if !crate::system::is_youtube(&url) {
        return Err("Bande-annonce introuvable.".into());
    }
    Ok(json!({ "url": url }))
}

/// Démarrage automatique : c'est Docker (ou systemd) qui relance le service.
#[tauri::command]
pub async fn set_autostart(enabled: bool) -> CommandResult<()> {
    Ok(())
}

/// Pas de gestionnaire de fichiers à ouvrir sur le serveur : on rappelle
/// où se trouve le dossier.
#[tauri::command]
pub fn open_folder(path: String) -> CommandResult<()> {
    Err(format!("Ce dossier est sur le serveur : {path}"))
}

/// La page de WireGuard est ouverte par le navigateur.
#[tauri::command]
pub fn open_wireguard_download() -> CommandResult<()> {
    Ok(())
}

/// Relancer la fenêtre : le navigateur recharge la page.
#[tauri::command]
pub fn app_restart() {}

/// Mise à jour de la fenêtre : sans objet (l'image Docker se met à jour).
#[tauri::command]
pub fn update_restart() -> CommandResult<()> {
    Ok(())
}

/// Réglages › Torznab : en version web, la page montre le Torznab de
/// veldra-web (celui que Prowlarr utilise), pas celui du service. C'est
/// `server.rs` qui répond, car il connaît la clé et l'adresse vue par le
/// navigateur ; ces versions ne servent qu'à l'aiguillage.
const TORZNAB_WEB: &str = "Torznab de veldra-web : voir Réglages › Torznab.";

#[tauri::command]
pub async fn torznab_get() -> CommandResult<Value> {
    Err(TORZNAB_WEB.into())
}

#[tauri::command]
pub async fn torznab_renew_key() -> CommandResult<Value> {
    Err(TORZNAB_WEB.into())
}

#[tauri::command]
pub async fn torznab_set_lan(lan: bool) -> CommandResult<Value> {
    Err(TORZNAB_WEB.into())
}

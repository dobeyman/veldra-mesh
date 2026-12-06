//! Lien avec `veldrad`, version serveur.
//!
//! L'appli de bureau relance elle-même le service s'il ne répond plus. Ici
//! `veldrad` vit dans son propre conteneur (ou sous systemd) : c'est Docker
//! qui le relance. veldra-web ne lance donc jamais de second service, il
//! attend simplement qu'il revienne.

use std::path::PathBuf;

use veldra_core::local_api::{self, NetStatus};

pub struct ServiceLink;

impl ServiceLink {
    pub fn new() -> Self {
        Self
    }

    /// État du réseau tel que l'affiche l'interface.
    pub fn status(&self) -> NetStatus {
        match local_api::fetch_status() {
            Ok(status) => status,
            Err(local_api::ClientError::Refused(m)) if m == local_api::STARTING => NetStatus {
                state: "redemarrage".into(),
                ..NetStatus::default()
            },
            Err(local_api::ClientError::Busy) => NetStatus {
                state: "occupe".into(),
                ..NetStatus::default()
            },
            Err(_) => NetStatus {
                state: "service_arrete".into(),
                ..NetStatus::default()
            },
        }
    }

    #[allow(dead_code)]
    pub fn ensure_running(&self) {}
}

/// Le service est relancé par Docker (ou systemd), pas par l'interface.
pub fn ensure_running() {}

/// Aucune commande `veldrad` n'est lancée d'ici (démarrage auto, relance…).
pub fn spawn(_action: &str) -> std::io::Result<std::process::Child> {
    Err(std::io::Error::other(
        "veldrad est géré par Docker (ou systemd), pas par l'interface web",
    ))
}

/// Pas de `veldrad` à lancer à côté de veldra-web.
pub(crate) fn service_exe() -> Option<PathBuf> {
    None
}

//! Réglages de veldra-web, lus dans l'environnement (voir web/README.md).

use std::net::SocketAddr;
use std::path::PathBuf;

pub struct Config {
    /// Adresse d'écoute (`VELDRA_WEB_LISTEN`, 0.0.0.0:8080 par défaut).
    pub listen: SocketAddr,
    /// Mot de passe de l'interface (`VELDRA_WEB_PASSWORD`).
    pub password: Option<String>,
    /// `VELDRA_WEB_AUTH=off` : pas de mot de passe (derrière un proxy qui
    /// authentifie déjà).
    pub auth_disabled: bool,
    /// Cookie réservé au HTTPS (`VELDRA_WEB_SECURE_COOKIE=1`).
    pub secure_cookie: bool,
    /// Fichiers de l'interface (`VELDRA_WEB_UI_DIR`).
    pub ui_dir: PathBuf,
    /// Dossiers du serveur qu'on peut parcourir pour choisir un dossier ou
    /// un fichier (`VELDRA_WEB_ROOTS`, séparés par `:`).
    pub roots: Vec<PathBuf>,
    /// Fichiers de travail : envois, fichiers à télécharger.
    pub work_dir: PathBuf,
    /// Clé du point Torznab (`VELDRA_TORZNAB_KEY`) ; sans clé, pas de Torznab.
    pub torznab_key: Option<String>,
    /// Demander aussi aux autres Veldra quand le catalogue trouve peu de
    /// fiches (`VELDRA_TORZNAB_REMOTE`, oui par défaut).
    pub torznab_remote: bool,
    /// Adresse publique de veldra-web pour les liens Torznab
    /// (`VELDRA_WEB_PUBLIC_URL`) ; sinon déduite de la requête.
    pub public_url: Option<String>,
    /// Jeton du point appelé par gluetun pour le port redirigé
    /// (`VELDRA_PF_TOKEN`) ; sans jeton, point désactivé.
    pub pf_token: Option<String>,
    /// Dossier de téléchargement imposé au service (`VELDRA_DOWNLOAD_DIR`).
    pub download_dir: Option<PathBuf>,
    /// Serveur de contrôle de gluetun (`VELDRA_GLUETUN_URL`), pour suivre le
    /// port redirigé par le VPN.
    pub gluetun_url: Option<String>,
    /// Clé d'API de ce serveur de contrôle (`VELDRA_GLUETUN_APIKEY`).
    pub gluetun_apikey: Option<String>,
    /// `VELDRA_UPDATES=off` : mises à jour du service désactivées (l'image
    /// Docker se met à jour à la place ; un binaire du fork ne doit pas être
    /// remplacé par la version officielle).
    pub updates_off: bool,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn flag(name: &str, default: bool) -> bool {
    match var(name).as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "true" | "yes" | "oui" | "on") => true,
        Some("0" | "false" | "no" | "non" | "off") => false,
        _ => default,
    }
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let listen = var("VELDRA_WEB_LISTEN")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|_| "VELDRA_WEB_LISTEN doit ressembler à 0.0.0.0:8080".to_owned())?;
        let auth_disabled = var("VELDRA_WEB_AUTH").is_some_and(|v| v.eq_ignore_ascii_case("off"));
        let password = var("VELDRA_WEB_PASSWORD");
        if password.is_none() && !auth_disabled {
            return Err(
                "définis VELDRA_WEB_PASSWORD (mot de passe de l'interface), \
                 ou VELDRA_WEB_AUTH=off si un proxy authentifie déjà"
                    .into(),
            );
        }
        if let Some(p) = &password {
            if p.chars().count() < 8 {
                return Err("VELDRA_WEB_PASSWORD doit faire au moins 8 caractères".into());
            }
        }
        let ui_dir = var("VELDRA_WEB_UI_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_ui_dir);
        if !ui_dir.join("index.html").is_file() {
            return Err(format!(
                "interface introuvable dans {} (VELDRA_WEB_UI_DIR)",
                ui_dir.display()
            ));
        }
        let roots: Vec<PathBuf> = var("VELDRA_WEB_ROOTS")
            .map(|v| {
                v.split(':')
                    .filter(|p| !p.trim().is_empty())
                    .map(|p| PathBuf::from(p.trim()))
                    .collect()
            })
            .unwrap_or_else(|| {
                ["/downloads"]
                    .into_iter()
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir())
                    .chain(dirs_home())
                    .take(1)
                    .collect()
            });
        if let Some(bad) = roots.iter().find(|r| !r.is_absolute()) {
            return Err(format!(
                "VELDRA_WEB_ROOTS : {} n'est pas un chemin absolu",
                bad.display()
            ));
        }
        let torznab_key = var("VELDRA_TORZNAB_KEY");
        if let Some(k) = &torznab_key {
            if k.len() < 16 {
                return Err("VELDRA_TORZNAB_KEY doit faire au moins 16 caractères".into());
            }
        }
        let pf_token = var("VELDRA_PF_TOKEN");
        if let Some(k) = &pf_token {
            if k.len() < 16 {
                return Err("VELDRA_PF_TOKEN doit faire au moins 16 caractères".into());
            }
        }
        let public_url = var("VELDRA_WEB_PUBLIC_URL").map(|u| u.trim_end_matches('/').to_owned());
        if let Some(u) = &public_url {
            if !(u.starts_with("http://") || u.starts_with("https://")) {
                return Err("VELDRA_WEB_PUBLIC_URL doit commencer par http:// ou https://".into());
            }
        }
        let gluetun_url = var("VELDRA_GLUETUN_URL").map(|u| u.trim_end_matches('/').to_owned());
        if let Some(u) = &gluetun_url {
            if !u.starts_with("http://") && !u.starts_with("https://") {
                return Err(
                    "VELDRA_GLUETUN_URL doit commencer par http:// (ex. http://127.0.0.1:8000)"
                        .into(),
                );
            }
        }
        let download_dir = var("VELDRA_DOWNLOAD_DIR").map(PathBuf::from);
        if download_dir.as_ref().is_some_and(|d| !d.is_absolute()) {
            return Err("VELDRA_DOWNLOAD_DIR doit être un chemin absolu".into());
        }
        Ok(Self {
            listen,
            password,
            auth_disabled,
            secure_cookie: flag("VELDRA_WEB_SECURE_COOKIE", false),
            ui_dir,
            roots,
            work_dir: veldra_core::paths::data_dir().join("web"),
            torznab_key,
            torznab_remote: flag("VELDRA_TORZNAB_REMOTE", true),
            public_url,
            pf_token,
            download_dir,
            gluetun_url,
            gluetun_apikey: var("VELDRA_GLUETUN_APIKEY"),
            updates_off: !flag("VELDRA_UPDATES", true),
        })
    }

    /// Résumé au démarrage, sans aucun secret.
    pub fn describe(&self) {
        eprintln!(
            "veldra-web {} : interface {}, mot de passe {}, Torznab {}, port redirigé {}",
            veldra_core::release::VERSION,
            self.ui_dir.display(),
            if self.auth_disabled {
                "désactivé"
            } else {
                "oui"
            },
            if self.torznab_key.is_some() {
                "oui"
            } else {
                "non (VELDRA_TORZNAB_KEY)"
            },
            match (&self.gluetun_url, &self.pf_token) {
                (Some(_), _) => "suivi via gluetun",
                (None, Some(_)) => "poussé par gluetun",
                (None, None) => "non",
            },
        );
        let roots: Vec<String> = self.roots.iter().map(|r| r.display().to_string()).collect();
        eprintln!("veldra-web : dossiers parcourables : {}", roots.join(", "));
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

/// Installé (Docker) : /usr/share/veldra-web/ui. Sinon, le dossier `app/ui`
/// du dépôt (développement).
fn default_ui_dir() -> PathBuf {
    let installed = PathBuf::from("/usr/share/veldra-web/ui");
    if installed.join("index.html").is_file() {
        return installed;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/ui")
}

//! Fichiers entre le navigateur et le serveur :
//!
//! - envoi (`/web/upload`) : un .torrent ou une sauvegarde choisis sur
//!   l'ordinateur de l'utilisateur, rangés sur le serveur ;
//! - téléchargement (`/web/download/…`) : fichiers « enregistrés » par une
//!   commande (sauvegarde, .torrent, guide…), voir `tauri::dialog` ;
//! - parcours des dossiers du serveur (`/web/fs`) pour choisir un dossier
//!   à partager ou un dossier de téléchargement.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;

/// Un fichier à télécharger reste disponible 15 minutes.
const DOWNLOAD_TTL: Duration = Duration::from_secs(15 * 60);
/// Envois et fichiers préparés : effacés au bout d'un jour.
const KEEP_FILES: Duration = Duration::from_secs(24 * 3600);
/// Taille maximale d'un envoi.
pub const MAX_UPLOAD: usize = 64 * 1024 * 1024;

pub struct Files {
    work_dir: PathBuf,
    roots: Vec<PathBuf>,
    downloads: Mutex<HashMap<String, (PathBuf, Instant)>>,
}

#[derive(Serialize)]
pub struct Offer {
    pub url: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

#[derive(Serialize)]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    pub roots: Vec<String>,
    pub entries: Vec<Entry>,
}

/// Nom de fichier sûr (sans dossier ni caractère gênant).
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    let short: String = cleaned.chars().take(150).collect();
    if short.is_empty() {
        "fichier".into()
    } else {
        short
    }
}

/// Chemin absolu sans `..` ni `.` : on le compare ensuite aux racines.
fn normalized(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::RootDir | Component::Prefix(_) => out.push(c.as_os_str()),
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
        }
    }
    Some(out)
}

impl Files {
    pub fn new(work_dir: PathBuf, roots: Vec<PathBuf>) -> Self {
        Self {
            work_dir,
            roots,
            downloads: Mutex::new(HashMap::new()),
        }
    }

    /// Dossier propre à une requête, où une commande peut « enregistrer ».
    pub fn outbox(&self, request_id: &str) -> PathBuf {
        self.work_dir.join("sortie").join(request_id)
    }

    fn uploads_dir(&self) -> PathBuf {
        self.work_dir.join("envois")
    }

    /// Chemin choisi dans le navigateur : un dossier parcourable, ou un
    /// fichier envoyé. Rien d'autre (l'interface ne propose que ceux-là).
    pub fn picked(&self, path: &Path) -> Option<PathBuf> {
        let clean = normalized(path)?;
        let uploads = normalized(&self.uploads_dir())?;
        if clean.starts_with(&uploads) && clean != uploads {
            return Some(clean);
        }
        self.allowed(&clean)
    }

    /// Range un fichier envoyé par le navigateur ; renvoie son chemin.
    pub fn store_upload(&self, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
        let dir = self
            .uploads_dir()
            .join(crate::auth::random_token().get(..16).unwrap_or("x"));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(safe_name(name));
        veldra_core::fsutil::write_private(&path, bytes)?;
        Ok(path)
    }

    /// Propose au navigateur un fichier préparé par une commande.
    pub fn offer(&self, path: PathBuf) -> Offer {
        let token = crate::auth::random_token();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "fichier".into());
        let mut downloads = self.downloads.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        downloads.retain(|_, (_, until)| *until > now);
        downloads.insert(token.clone(), (path, now + DOWNLOAD_TTL));
        Offer {
            url: format!("/web/download/{token}"),
            name,
        }
    }

    pub fn download(&self, token: &str) -> Option<PathBuf> {
        let downloads = self.downloads.lock().unwrap_or_else(|e| e.into_inner());
        downloads
            .get(token)
            .filter(|(_, until)| *until > Instant::now())
            .map(|(p, _)| p.clone())
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Le chemin est-il dans un des dossiers qu'on peut parcourir ?
    pub fn allowed(&self, path: &Path) -> Option<PathBuf> {
        let path = normalized(path)?;
        // Les liens symboliques sont suivis, puis la cible revérifiée.
        let real = path.canonicalize().unwrap_or_else(|_| path.clone());
        self.roots
            .iter()
            .filter_map(|r| {
                let r = normalized(r)?;
                let real_root = r.canonicalize().unwrap_or_else(|_| r.clone());
                Some((r, real_root))
            })
            .any(|(root, real_root)| path.starts_with(&root) && real.starts_with(&real_root))
            .then_some(path)
    }

    /// Contenu d'un dossier autorisé (dossiers d'abord, fichiers si demandé).
    pub fn list(&self, path: Option<&str>, with_files: bool) -> Result<Listing, String> {
        let roots: Vec<String> = self
            .roots
            .iter()
            .map(|r| r.to_string_lossy().into_owned())
            .collect();
        let wanted = match path.filter(|p| !p.is_empty()) {
            Some(p) => PathBuf::from(p),
            None => self
                .roots
                .first()
                .cloned()
                .ok_or("Aucun dossier à parcourir (VELDRA_WEB_ROOTS).")?,
        };
        let dir = self
            .allowed(&wanted)
            .ok_or("Ce dossier n'est pas dans les dossiers autorisés (VELDRA_WEB_ROOTS).")?;
        let read = std::fs::read_dir(&dir).map_err(|e| format!("Dossier illisible : {e}"))?;
        let mut entries: Vec<Entry> = read
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    return None;
                }
                let dir = e.path().is_dir();
                (dir || with_files).then_some(Entry { name, dir })
            })
            .collect();
        entries.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        entries.truncate(2000);
        let parent = dir
            .parent()
            .filter(|p| self.allowed(p).is_some())
            .map(|p| p.to_string_lossy().into_owned());
        Ok(Listing {
            path: dir.to_string_lossy().into_owned(),
            parent,
            roots,
            entries,
        })
    }

    /// Efface envois et fichiers préparés trop anciens.
    fn cleanup(&self) {
        for sub in ["envois", "sortie"] {
            let Ok(read) = std::fs::read_dir(self.work_dir.join(sub)) else {
                continue;
            };
            for entry in read.filter_map(Result::ok) {
                let old = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| SystemTime::now().duration_since(t).ok())
                    .is_some_and(|age| age > KEEP_FILES);
                if old {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
    }
}

pub fn start_cleanup(files: Arc<Files>) {
    tokio::spawn(async move {
        loop {
            let f = Arc::clone(&files);
            let _ = tokio::task::spawn_blocking(move || f.cleanup()).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_et_chemins() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\x\\film?.torrent"), "film_.torrent");
        assert_eq!(safe_name(".."), "fichier");
        assert_eq!(
            normalized(Path::new("/downloads/a/../../etc")),
            Some(PathBuf::from("/etc"))
        );
        assert_eq!(normalized(Path::new("relatif")), None);
    }

    #[test]
    fn dossiers_autorises() {
        let root = std::env::temp_dir().join(format!("veldra-web-fs-{}", std::process::id()));
        std::fs::create_dir_all(root.join("films/2024")).unwrap();
        std::fs::write(root.join("films/a.mkv"), b"x").unwrap();
        let files = Files::new(root.join(".work"), vec![root.clone()]);
        assert!(files.allowed(&root.join("films")).is_some());
        assert!(files.allowed(&root.join("films/../../etc")).is_none());
        assert!(files.allowed(Path::new("/etc")).is_none());
        let listing = files
            .list(Some(&root.join("films").to_string_lossy()), true)
            .unwrap();
        assert_eq!(listing.entries.len(), 2);
        assert!(listing.entries[0].dir);
        assert_eq!(listing.parent.as_deref(), Some(root.to_str().unwrap()));
        let top = files.list(None, false).unwrap();
        assert_eq!(top.parent, None, "on ne remonte pas au-dessus d'une racine");
        assert!(files.list(Some("/etc"), false).is_err());
        // Choix venus du navigateur : dossiers autorisés et fichiers envoyés.
        assert!(files.picked(&root.join("films")).is_some());
        let sent = files.store_upload("a.torrent", b"d8:announce0:e").unwrap();
        assert_eq!(files.picked(&sent), Some(sent.clone()));
        let sneaky = root.join(".work/envois/x/../../../../etc/passwd");
        assert!(files.picked(&sneaky).is_none());
        assert!(files.picked(Path::new("/etc/passwd")).is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}

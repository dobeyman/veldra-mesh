//! Trousseau du système (Secret Service, Windows, macOS) derrière
//! l'interface `SecretStore`.
//! Les appels sont bloquants : on les fait toujours hors du fil principal.
//!
//! Sur un serveur sans bureau (Docker, NAS), il n'y a pas de trousseau :
//! `VELDRA_SECRETS_FILE` désigne alors un fichier JSON privé (0600) qui le
//! remplace, partagé par le service et l'interface web.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::paths::APP_ID;
use crate::secrets::{SecretError, SecretStore};

pub struct Keychain;

/// Fichier de secrets choisi par `VELDRA_SECRETS_FILE`, s'il y en a un.
fn secrets_file() -> Option<PathBuf> {
    std::env::var_os("VELDRA_SECRETS_FILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Secrets rangés dans un fichier JSON privé, à la place du trousseau.
pub struct FileSecrets(pub PathBuf);

impl SecretStore for FileSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(file_load(&self.0)?.remove(key))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        let mut map = file_load(&self.0)?;
        map.insert(key.to_owned(), value.to_owned());
        file_save(&self.0, &map)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        let mut map = file_load(&self.0)?;
        if map.remove(key).is_some() {
            file_save(&self.0, &map)?;
        }
        Ok(())
    }
}

fn file_load(path: &Path) -> Result<BTreeMap<String, String>, SecretError> {
    match std::fs::read(path) {
        Ok(raw) if raw.iter().all(u8::is_ascii_whitespace) => Ok(BTreeMap::new()),
        Ok(raw) => serde_json::from_slice(&raw)
            .map_err(|e| SecretError(format!("fichier de secrets illisible : {e}"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(SecretError(format!("fichier de secrets illisible : {e}"))),
    }
}

fn file_save(path: &Path, map: &BTreeMap<String, String>) -> Result<(), SecretError> {
    let raw = serde_json::to_vec_pretty(map).map_err(|e| SecretError(e.to_string()))?;
    crate::fsutil::write_private(path, &raw)
        .map_err(|e| SecretError(format!("fichier de secrets impossible à écrire : {e}")))
}

fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
    if relay() {
        return Err(SecretError("pas de trousseau sur un serveur relais".into()));
    }
    keyring::Entry::new(APP_ID, key).map_err(|e| SecretError(e.to_string()))
}

/// Relais sur un serveur (Réglages › Serveur) : aucun trousseau de bureau,
/// on n'essaie même pas de le joindre.
fn relay() -> bool {
    std::env::var_os("VELDRA_RELAIS").is_some()
}

impl SecretStore for Keychain {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        if let Some(path) = secrets_file() {
            return FileSecrets(path).get(key);
        }
        if relay() {
            return Ok(None);
        }
        match entry(key)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        if let Some(path) = secrets_file() {
            return FileSecrets(path).set(key, value);
        }
        entry(key)?
            .set_password(value)
            .map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        if let Some(path) = secrets_file() {
            return FileSecrets(path).delete(key);
        }
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_de_secrets() {
        let dir = std::env::temp_dir().join(format!("veldra-secrets-{}", std::process::id()));
        let store = FileSecrets(dir.join("secrets.json"));
        assert_eq!(store.get("tmdb").unwrap(), None);
        store.set("tmdb", "abc").unwrap();
        store.set("igdb", "def").unwrap();
        assert_eq!(store.get("tmdb").unwrap().as_deref(), Some("abc"));
        store.delete("tmdb").unwrap();
        assert_eq!(store.get("tmdb").unwrap(), None);
        assert_eq!(store.get("igdb").unwrap().as_deref(), Some("def"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("secrets.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "le fichier de secrets doit rester privé");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

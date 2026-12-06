//! Remplaçant de `tauri` pour veldra-web.
//!
//! Les commandes de l'appli de bureau (`app/src-tauri/src/*.rs`) sont
//! compilées telles quelles dans le service web. Elles n'utilisent de Tauri
//! que quelques noms : l'attribut `#[command]`, `State`, `AppHandle`, les
//! fenêtres de choix de fichier et `tauri::http`. Ce crate les fournit avec
//! un comportement de serveur :
//!
//! - choisir un fichier ou un dossier : le navigateur l'a déjà choisi
//!   (dossier du serveur ou fichier envoyé), le chemin arrive avec la
//!   requête (`Request::picked`) ;
//! - enregistrer un fichier : il est écrit dans un dossier propre à la
//!   requête (`Request::outbox`), puis proposé au téléchargement.

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use http;
pub use veldra_tauri_shim_macros::command;

/// Fils d'exécution : ceux du runtime tokio de veldra-web.
pub mod async_runtime {
    use std::future::Future;

    pub fn spawn_blocking<F, R>(job: F) -> tokio::task::JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        tokio::task::spawn_blocking(job)
    }

    pub fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(future)
    }
}

/// État partagé passé aux commandes (`State<'_, AppState>`).
pub struct State<'r, T: Send + Sync + 'static>(&'r T);

impl<'r, T: Send + Sync + 'static> State<'r, T> {
    pub fn new(value: &'r T) -> Self {
        Self(value)
    }

    pub fn inner(&self) -> &'r T {
        self.0
    }
}

impl<T: Send + Sync + 'static> Clone for State<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync + 'static> Copy for State<'_, T> {}

impl<T: Send + Sync + 'static> Deref for State<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
    }
}

/// Ce qu'une requête web apporte à une commande.
#[derive(Debug, Default)]
pub struct Request {
    /// Fichier ou dossier choisi dans le navigateur avant l'appel.
    pub picked: Option<PathBuf>,
    /// Dossier où ranger les fichiers « enregistrés » par la commande.
    pub outbox: Option<PathBuf>,
    /// Fichiers enregistrés pendant la commande, à faire télécharger.
    pub saved: Mutex<Vec<PathBuf>>,
}

/// Poignée de l'application : ici, le contexte de la requête en cours.
#[derive(Debug, Clone, Default)]
pub struct AppHandle(Arc<Request>);

impl AppHandle {
    pub fn new(request: Request) -> Self {
        Self(Arc::new(request))
    }

    pub fn request(&self) -> &Request {
        &self.0
    }

    /// Relancer la fenêtre : dans le navigateur, la page se recharge seule.
    pub fn restart(&self) {}

    /// Quitter la fenêtre : rien à faire côté serveur.
    pub fn exit(&self, _code: i32) {}
}

/// Fenêtres de choix de fichier (`tauri_plugin_dialog`), version serveur.
pub mod dialog {
    use std::path::PathBuf;

    use super::AppHandle;

    pub trait DialogExt {
        fn dialog(&self) -> Dialog;
    }

    impl DialogExt for AppHandle {
        fn dialog(&self) -> Dialog {
            Dialog(self.clone())
        }
    }

    pub struct Dialog(AppHandle);

    impl Dialog {
        pub fn file(&self) -> FileDialogBuilder {
            FileDialogBuilder {
                app: self.0.clone(),
                name: None,
            }
        }
    }

    pub struct FileDialogBuilder {
        app: AppHandle,
        name: Option<String>,
    }

    /// Chemin rendu par une fenêtre de choix.
    #[derive(Debug, Clone)]
    pub struct FilePath(PathBuf);

    impl FilePath {
        pub fn into_path(self) -> Result<PathBuf, std::convert::Infallible> {
            Ok(self.0)
        }
    }

    /// Nom de fichier sans dossier ni caractère gênant.
    fn safe_file_name(name: &str) -> String {
        let cleaned: String = name
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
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

    impl FileDialogBuilder {
        pub fn add_filter(self, _name: impl Into<String>, _extensions: &[&str]) -> Self {
            self
        }

        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.name = Some(name.into());
            self
        }

        pub fn set_title(self, _title: impl Into<String>) -> Self {
            self
        }

        /// Le fichier a été choisi (ou envoyé) dans le navigateur.
        pub fn blocking_pick_file(self) -> Option<FilePath> {
            self.app.request().picked.clone().map(FilePath)
        }

        /// Le dossier a été choisi dans le navigateur, parmi ceux du serveur.
        pub fn blocking_pick_folder(self) -> Option<FilePath> {
            self.app.request().picked.clone().map(FilePath)
        }

        /// « Enregistrer sous » : un fichier du dossier de la requête, que
        /// le navigateur téléchargera ensuite.
        pub fn blocking_save_file(self) -> Option<FilePath> {
            let request = self.app.request();
            let outbox = request.outbox.clone()?;
            std::fs::create_dir_all(&outbox).ok()?;
            let path = outbox.join(safe_file_name(self.name.as_deref().unwrap_or("fichier")));
            request.saved.lock().ok()?.push(path.clone());
            Some(FilePath(path))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::Request;

        #[test]
        fn choix_et_enregistrement() {
            let dir = std::env::temp_dir().join(format!("veldra-shim-{}", std::process::id()));
            let app = AppHandle::new(Request {
                picked: Some(PathBuf::from("/downloads/films")),
                outbox: Some(dir.clone()),
                ..Request::default()
            });
            let picked = app.dialog().file().blocking_pick_folder().unwrap();
            assert_eq!(picked.into_path().unwrap(), PathBuf::from("/downloads/films"));
            let saved = app
                .dialog()
                .file()
                .set_file_name("../Film: le retour?.torrent")
                .blocking_save_file()
                .unwrap()
                .into_path()
                .unwrap();
            assert_eq!(saved, dir.join("_Film_ le retour_.torrent"));
            assert_eq!(app.request().saved.lock().unwrap().len(), 1);
            let none = AppHandle::default();
            assert!(none.dialog().file().blocking_pick_file().is_none());
            assert!(none.dialog().file().blocking_save_file().is_none());
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

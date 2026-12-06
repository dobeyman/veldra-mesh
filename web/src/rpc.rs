//! Ce qu'il faut pour appeler une commande de l'appli depuis le navigateur
//! (`POST /api/cmd/<nom>`, voir `dispatch.rs`, produit par
//! `web/tools/gen_dispatch.py`).
//!
//! Comme Tauri, les arguments arrivent en objet JSON aux clés camelCase
//! (`acceptTerms` pour `accept_terms`) ; une erreur de commande est le
//! texte renvoyé par la commande.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::state::AppState;

/// Contexte d'un appel : état partagé, et poignée propre à la requête
/// (chemin choisi dans le navigateur, fichiers à faire télécharger).
pub struct Cx {
    pub state: &'static AppState,
    pub app: tauri::AppHandle,
}

impl Cx {
    pub fn state(&self) -> tauri::State<'static, AppState> {
        tauri::State::new(self.state)
    }

    pub fn app(&self) -> tauri::AppHandle {
        self.app.clone()
    }
}

#[derive(Debug)]
pub enum Failure {
    /// Commande inconnue.
    Unknown,
    /// Arguments mal formés.
    BadArgs(String),
    /// La commande a renvoyé une erreur (texte pour l'utilisateur).
    Command(String),
}

pub type Reply = Result<Value, Failure>;

/// Argument `name` (camelCase) ; absent, il vaut `null` (donc `None`).
pub fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, Failure> {
    let value = args.get(name).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value)
        .map_err(|e| Failure::BadArgs(format!("argument « {name} » : {e}")))
}

/// Résultat d'une commande qui renvoie `CommandResult<T>`.
pub fn res<T: Serialize>(result: Result<T, String>) -> Reply {
    match result {
        Ok(value) => serde_json::to_value(value).map_err(|e| Failure::Command(e.to_string())),
        Err(message) => Err(Failure::Command(message)),
    }
}

/// Résultat d'une commande qui renvoie directement sa valeur.
pub fn plain<T: Serialize>(value: T) -> Reply {
    serde_json::to_value(value).map_err(|e| Failure::Command(e.to_string()))
}

/// Commande synchrone : hors des fils du serveur, elle peut bloquer.
pub async fn blocking<R: Send + 'static>(
    job: impl FnOnce() -> R + Send + 'static,
) -> Result<R, Failure> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|_| Failure::Command("Erreur interne.".into()))
}

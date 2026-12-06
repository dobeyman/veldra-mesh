//! Accès à l'interface : un mot de passe, puis un cookie de session.
//!
//! - Le cookie est `HttpOnly` et `SameSite=Strict` : une autre page web ne
//!   peut ni le lire ni le faire envoyer.
//! - Chaque demande qui change quelque chose porte en plus l'en-tête
//!   `X-Veldra-Web: 1` (voir `server::require_header`) : un formulaire d'un
//!   autre site ne peut pas l'ajouter.
//! - Les échecs de connexion sont ralentis, puis bloqués un moment.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub const COOKIE: &str = "veldra_web";
/// Une session dure 30 jours sans visite.
const SESSION_TTL: Duration = Duration::from_secs(30 * 24 * 3600);
/// Au plus 10 échecs par quart d'heure, puis on refuse.
const MAX_FAILURES: usize = 10;
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);

pub struct Auth {
    password_hash: Option<[u8; 32]>,
    sessions: Mutex<HashMap<String, Instant>>,
    failures: Mutex<VecDeque<Instant>>,
    secure_cookie: bool,
}

pub enum LoginError {
    Wrong,
    TooMany,
}

fn hash(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Comparaison à temps constant de deux secrets.
pub fn same_secret(given: &str, expected: &str) -> bool {
    hash(given).ct_eq(&hash(expected)).into()
}

impl Auth {
    pub fn new(password: Option<&str>, secure_cookie: bool) -> Self {
        Self {
            password_hash: password.map(hash),
            sessions: Mutex::new(HashMap::new()),
            failures: Mutex::new(VecDeque::new()),
            secure_cookie,
        }
    }

    /// Sans mot de passe (`VELDRA_WEB_AUTH=off`), tout est ouvert.
    pub fn disabled(&self) -> bool {
        self.password_hash.is_none()
    }

    pub fn login(&self, password: &str) -> Result<String, LoginError> {
        let Some(expected) = self.password_hash else {
            return Ok(random_token());
        };
        let now = Instant::now();
        {
            let mut failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
            while failures
                .front()
                .is_some_and(|t| now.duration_since(*t) > FAILURE_WINDOW)
            {
                failures.pop_front();
            }
            if failures.len() >= MAX_FAILURES {
                return Err(LoginError::TooMany);
            }
        }
        if bool::from(hash(password).ct_eq(&expected)) {
            let token = random_token();
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            sessions.retain(|_, until| *until > now);
            sessions.insert(token.clone(), now + SESSION_TTL);
            Ok(token)
        } else {
            self.failures
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(now);
            Err(LoginError::Wrong)
        }
    }

    /// Session valable ? Chaque visite la prolonge.
    pub fn check(&self, token: &str) -> bool {
        if self.disabled() {
            return true;
        }
        let now = Instant::now();
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        match sessions.get_mut(token) {
            Some(until) if *until > now => {
                *until = now + SESSION_TTL;
                true
            }
            Some(_) => {
                sessions.remove(token);
                false
            }
            None => false,
        }
    }

    pub fn logout(&self, token: &str) {
        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(token);
    }

    pub fn set_cookie(&self, token: &str) -> String {
        format!(
            "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}",
            SESSION_TTL.as_secs(),
            if self.secure_cookie { "; Secure" } else { "" }
        )
    }

    pub fn clear_cookie(&self) -> String {
        format!(
            "{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{}",
            if self.secure_cookie { "; Secure" } else { "" }
        )
    }
}

/// Valeur du cookie de session dans l'en-tête `Cookie`.
pub fn cookie_token(headers: &http::HeaderMap) -> Option<String> {
    headers
        .get_all(http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value.to_owned())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mot_de_passe_et_session() {
        let auth = Auth::new(Some("correct horse battery"), false);
        assert!(matches!(auth.login("faux"), Err(LoginError::Wrong)));
        let token = auth.login("correct horse battery").ok().unwrap();
        assert!(auth.check(&token));
        assert!(!auth.check("autre"));
        auth.logout(&token);
        assert!(!auth.check(&token));
    }

    #[test]
    fn trop_d_echecs() {
        let auth = Auth::new(Some("correct horse battery"), false);
        for _ in 0..MAX_FAILURES {
            assert!(matches!(auth.login("faux"), Err(LoginError::Wrong)));
        }
        assert!(matches!(
            auth.login("correct horse battery"),
            Err(LoginError::TooMany)
        ));
    }

    #[test]
    fn lecture_du_cookie() {
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::COOKIE,
            "a=1; veldra_web=abc123; b=2".parse().unwrap(),
        );
        assert_eq!(cookie_token(&headers).as_deref(), Some("abc123"));
        let auth = Auth::new(Some("correct horse battery"), true);
        assert!(auth.set_cookie("x").contains("Secure"));
        assert!(auth.set_cookie("x").contains("HttpOnly"));
    }
}

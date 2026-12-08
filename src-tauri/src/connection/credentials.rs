use crate::error::{AppError, error_code};
use keyring::Entry;
use std::collections::HashMap;
#[cfg(test)]
use std::sync::{Arc, Mutex};

// Keep the credential service name stable so saved connections keep working
// across product renames.
const SERVICE: &str = "CloudDesk";

/// Keyring entry name for a saved connection. Every connection owns its own
/// entry so switching profiles never overwrites another set of credentials.
pub fn credential_user(connection_id: &str) -> String {
    format!("connection:{connection_id}")
}

pub trait CredentialBackend: Send + Sync {
    fn save(&mut self, user: &str, access_key: &str, secret_key: &str) -> Result<(), AppError>;
    fn load(&self, user: &str) -> Result<Option<(String, String)>, AppError>;
    fn delete(&mut self, user: &str) -> Result<(), AppError>;
}

struct KeyringBackend;

impl KeyringBackend {
    fn entry(user: &str) -> Result<Entry, AppError> {
        Entry::new(SERVICE, user).map_err(map_keyring_error)
    }
}

impl CredentialBackend for KeyringBackend {
    fn save(&mut self, user: &str, access_key: &str, secret_key: &str) -> Result<(), AppError> {
        let payload = serde_json::to_string(&(access_key, secret_key)).map_err(|error| {
            AppError::new(error_code::INTERNAL_ERROR, "无法序列化凭据", false)
                .with_detail(error.to_string())
        })?;
        Self::entry(user)?
            .set_password(&payload)
            .map_err(map_keyring_error)
    }

    fn load(&self, user: &str) -> Result<Option<(String, String)>, AppError> {
        match Self::entry(user)?.get_password() {
            Ok(payload) => {
                let pair = serde_json::from_str(&payload).map_err(|error| {
                    AppError::new(
                        error_code::INTERNAL_ERROR,
                        "系统凭据存储内容无法识别",
                        false,
                    )
                    .with_detail(error.to_string())
                })?;
                Ok(Some(pair))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn delete(&mut self, user: &str) -> Result<(), AppError> {
        match Self::entry(user)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }
}

fn map_keyring_error(error: keyring::Error) -> AppError {
    AppError::new(error_code::INTERNAL_ERROR, "无法访问系统凭据存储", false)
        .with_detail(error.to_string())
}

#[cfg(test)]
#[derive(Clone, Default)]
pub struct MemoryCredentialBackend {
    credentials: Arc<Mutex<HashMap<String, (String, String)>>>,
    fail_save: bool,
}

#[cfg(test)]
impl MemoryCredentialBackend {
    pub fn failing_save() -> Self {
        Self {
            fail_save: true,
            ..Self::default()
        }
    }

    pub fn credentials(&self, user: &str) -> Option<(String, String)> {
        self.credentials.lock().unwrap().get(user).cloned()
    }
}

#[cfg(test)]
impl CredentialBackend for MemoryCredentialBackend {
    fn save(&mut self, user: &str, access_key: &str, secret_key: &str) -> Result<(), AppError> {
        if self.fail_save {
            return Err(map_keyring_error(keyring::Error::PlatformFailure(
                "simulated failure".into(),
            )));
        }
        self.credentials.lock().unwrap().insert(
            user.to_string(),
            (access_key.to_string(), secret_key.to_string()),
        );
        Ok(())
    }

    fn load(&self, user: &str) -> Result<Option<(String, String)>, AppError> {
        Ok(self.credentials.lock().unwrap().get(user).cloned())
    }

    fn delete(&mut self, user: &str) -> Result<(), AppError> {
        self.credentials.lock().unwrap().remove(user);
        Ok(())
    }
}

pub struct CredentialStore {
    backend: Box<dyn CredentialBackend>,
    memory: HashMap<String, (String, String)>,
    secure_storage_available: bool,
}

impl Default for CredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore {
    pub fn new() -> Self {
        Self {
            backend: Box::new(KeyringBackend),
            memory: HashMap::new(),
            secure_storage_available: true,
        }
    }

    #[cfg(test)]
    fn with_backend(backend: Box<dyn CredentialBackend>) -> Self {
        Self {
            backend,
            memory: HashMap::new(),
            secure_storage_available: true,
        }
    }

    /// Returns `true` when the credentials were persisted to secure storage.
    /// On failure the credentials remain available for this session only.
    pub fn save(
        &mut self,
        user: &str,
        access_key: &str,
        secret_key: &str,
    ) -> Result<bool, AppError> {
        match self.backend.save(user, access_key, secret_key) {
            Ok(()) => {
                self.memory.insert(
                    user.to_string(),
                    (access_key.to_string(), secret_key.to_string()),
                );
                self.secure_storage_available = true;
                Ok(true)
            }
            Err(error) => {
                tracing::warn!(
                    code = %error.code,
                    "secure credential storage unavailable; keeping credentials in memory"
                );
                self.memory.insert(
                    user.to_string(),
                    (access_key.to_string(), secret_key.to_string()),
                );
                self.secure_storage_available = false;
                Ok(false)
            }
        }
    }

    pub fn load(&self, user: &str) -> Result<Option<(String, String)>, AppError> {
        if let Some(memory) = self.memory.get(user) {
            return Ok(Some(memory.clone()));
        }
        match self.backend.load(user) {
            Ok(credentials) => Ok(credentials),
            Err(error) => {
                tracing::warn!(code = %error.code, "failed to read secure credential storage");
                Ok(None)
            }
        }
    }

    pub fn delete(&mut self, user: &str) {
        self.memory.remove(user);
        if let Err(error) = self.backend.delete(user) {
            tracing::warn!(code = %error.code, "failed to delete secure credentials");
        }
    }

    pub fn has_credentials(&self, user: &str) -> bool {
        self.memory.contains_key(user) || matches!(self.backend.load(user), Ok(Some(_)))
    }

    /// Whether the keyring itself holds the secret. Unlike `has_credentials`
    /// this ignores the in-memory fallback, so a connection row can record
    /// whether the secret will survive a restart.
    pub fn persisted(&self, user: &str) -> bool {
        matches!(self.backend.load(user), Ok(Some(_)))
    }

    pub fn secure_storage_available(&self) -> bool {
        self.secure_storage_available
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_memory_when_backend_save_fails() {
        let mut store =
            CredentialStore::with_backend(Box::new(MemoryCredentialBackend::failing_save()));
        let user = credential_user("a");

        assert!(!store.save(&user, "ak", "sk").unwrap());
        assert_eq!(
            store.load(&user).unwrap(),
            Some(("ak".to_string(), "sk".to_string()))
        );
        assert!(!store.secure_storage_available());
    }

    #[test]
    fn delete_clears_memory_and_backend() {
        let backend = MemoryCredentialBackend::default();
        let probe = backend.clone();
        let mut store = CredentialStore::with_backend(Box::new(backend));
        let user = credential_user("a");

        assert!(store.save(&user, "ak", "sk").unwrap());
        assert_eq!(probe.credentials(&user), Some(("ak".into(), "sk".into())));

        store.delete(&user);
        assert_eq!(store.load(&user).unwrap(), None);
        assert_eq!(probe.credentials(&user), None);
        assert!(!store.has_credentials(&user));
    }

    #[test]
    fn load_returns_persisted_credentials() {
        let backend = MemoryCredentialBackend::default();
        let probe = backend.clone();
        let mut first = CredentialStore::with_backend(Box::new(backend));
        let user = credential_user("a");
        first.save(&user, "ak", "sk").unwrap();

        let second = CredentialStore::with_backend(Box::new(probe));
        assert_eq!(
            second.load(&user).unwrap(),
            Some(("ak".to_string(), "sk".to_string()))
        );
        assert!(second.has_credentials(&user));
    }

    #[test]
    fn persisted_ignores_the_memory_fallback() {
        let mut store =
            CredentialStore::with_backend(Box::new(MemoryCredentialBackend::failing_save()));
        let user = credential_user("a");

        assert!(!store.save(&user, "ak", "sk").unwrap());
        assert!(store.load(&user).unwrap().is_some());
        assert!(!store.persisted(&user));
    }

    #[test]
    fn persisted_reports_keyring_entries() {
        let mut store = CredentialStore::with_backend(Box::new(MemoryCredentialBackend::default()));
        let user = credential_user("a");

        assert!(store.save(&user, "ak", "sk").unwrap());
        assert!(store.persisted(&user));

        store.delete(&user);
        assert!(!store.persisted(&user));
    }

    #[test]
    fn connections_keep_separate_credentials() {
        let mut store = CredentialStore::with_backend(Box::new(MemoryCredentialBackend::default()));

        store.save(&credential_user("a"), "ak-a", "sk-a").unwrap();
        store.save(&credential_user("b"), "ak-b", "sk-b").unwrap();

        assert_eq!(
            store.load(&credential_user("a")).unwrap(),
            Some(("ak-a".to_string(), "sk-a".to_string()))
        );
        assert_eq!(
            store.load(&credential_user("b")).unwrap(),
            Some(("ak-b".to_string(), "sk-b".to_string()))
        );
    }
}

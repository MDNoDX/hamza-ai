//! macOS Keychain secret store (SECURITY_ARCHITECTURE §7).
//!
//! Secrets (provider API keys, later OAuth tokens) live only in the user's login keychain as
//! generic-password items under service [`KEYCHAIN_SERVICE`], one item per account. They are
//! carried in memory as [`SecretValue`], which has no `Serialize`, prints as `[redacted]` and
//! is wiped on drop. [`KeychainError`] never contains secret material.
//!
//! The file-based login keychain is used on purpose: the data-protection keychain needs a
//! keychain-access-group entitlement, which an ad-hoc signed app cannot carry.
//!
//! The audit chain anchor (K12) is stored here too via [`SecretAnchorStore`]: it is not
//! secret, but keeping it outside the SQLite file means rolling back or truncating the
//! database cannot roll the anchor back with it.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use hamza_audit::{Anchor, AnchorError, AnchorStore};
use security_framework::item::{ItemClass, ItemSearchOptions};
use security_framework::passwords::{
    PasswordOptions, delete_generic_password, generic_password, set_generic_password,
};
use thiserror::Error;
use zeroize::Zeroize;

/// Keychain service name for every HAMZA item.
pub const KEYCHAIN_SERVICE: &str = "ai.hamza.desktop";
/// Account holding the audit chain anchor (`<seq>:<hash>`).
pub const AUDIT_ANCHOR_ACCOUNT: &str = "audit:anchor";

const API_KEY_MIN: usize = 8;
const API_KEY_MAX: usize = 512;
const ACCOUNT_MAX: usize = 64;

// OSStatus codes (Security/SecBase.h).
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_USER_CANCELED: i32 = -128;
const ERR_SEC_AUTH_FAILED: i32 = -25293;
const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25308;

/// Errors from secret storage. Variants carry account names and OS status codes only, never
/// the secret value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeychainError {
    #[error("invalid keychain account name")]
    InvalidAccount,
    #[error("invalid keychain service name")]
    InvalidService,
    #[error("invalid provider id (expected 2-32 chars of a-z, 0-9, '_' or '-')")]
    InvalidProviderId,
    #[error("API key must be {API_KEY_MIN}-{API_KEY_MAX} characters after trimming")]
    ApiKeyLength,
    #[error("API key must contain only printable ASCII characters, without whitespace")]
    ApiKeyCharacters,
    #[error("stored secret is not valid UTF-8")]
    NotUtf8,
    /// The user denied or cancelled a Keychain prompt, or the keychain is locked and no
    /// interaction was allowed.
    #[error("keychain access was denied (OSStatus {code})")]
    Denied { code: i32 },
    #[error("keychain error (OSStatus {code}): {message}")]
    Os { code: i32, message: String },
    #[error("secret store lock poisoned")]
    Poisoned,
}

impl KeychainError {
    fn from_os(e: security_framework::base::Error) -> Self {
        let code = e.code();
        match code {
            ERR_SEC_USER_CANCELED | ERR_SEC_AUTH_FAILED | ERR_SEC_INTERACTION_NOT_ALLOWED => {
                KeychainError::Denied { code }
            }
            _ => KeychainError::Os {
                code,
                message: e.message().unwrap_or_default(),
            },
        }
    }
}

/// A secret held in memory. No `Serialize`, redacted `Debug`/`Display`, zeroed on drop.
///
/// Zeroing covers this buffer only: copies made by the OS (CFData passed to the Keychain) or
/// by callers before wrapping (e.g. an IPC `String`, moved in with [`SecretValue::new`]
/// without copying) are outside its control.
pub struct SecretValue(String);

impl SecretValue {
    /// Take ownership of `s` without copying it.
    pub fn new(s: impl Into<String>) -> Self {
        SecretValue(s.into())
    }

    /// Borrow the plaintext. Use only to hand it to the provider client or the Keychain.
    pub fn expose(&self) -> &str {
        &self.0
    }

    fn from_bytes(bytes: Vec<u8>) -> Result<Self, KeychainError> {
        String::from_utf8(bytes).map(SecretValue).map_err(|e| {
            let mut bytes = e.into_bytes();
            bytes.zeroize();
            KeychainError::NotUtf8
        })
    }
}

impl Clone for SecretValue {
    fn clone(&self) -> Self {
        SecretValue(self.0.clone())
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretValue([redacted])")
    }
}

impl fmt::Display for SecretValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// Secret storage backend. Object-safe and thread-safe so the core can hold
/// `Arc<dyn SecretStore>`.
pub trait SecretStore: Send + Sync {
    /// Create or replace the secret for `account`.
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError>;
    /// `Ok(None)` if no item exists.
    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError>;
    /// Remove the item; removing a missing item is not an error.
    fn delete(&self, account: &str) -> Result<(), KeychainError>;
    /// Whether an item exists, without reading the secret data.
    fn exists(&self, account: &str) -> Result<bool, KeychainError>;
}

impl<S: SecretStore + ?Sized> SecretStore for Arc<S> {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        (**self).set(account, value)
    }
    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        (**self).get(account)
    }
    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        (**self).delete(account)
    }
    fn exists(&self, account: &str) -> Result<bool, KeychainError> {
        (**self).exists(account)
    }
}

/// Account name for a provider's API key: `provider:<id>`, id matching
/// `^[a-z0-9][a-z0-9_-]{1,31}$`.
pub fn provider_account(provider_id: &str) -> Result<String, KeychainError> {
    let len_ok = (2..=32).contains(&provider_id.len());
    let mut chars = provider_id.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok =
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if len_ok && first_ok && rest_ok {
        Ok(format!("provider:{provider_id}"))
    } else {
        Err(KeychainError::InvalidProviderId)
    }
}

/// Trim and check a user-entered API key before storing it: 8-512 characters, printable
/// ASCII only (no whitespace, control or invisible Unicode characters such as zero-width
/// spaces picked up by copy-paste; no provider issues non-ASCII keys). Wrap the raw IPC string in a [`SecretValue`] first and
/// pass `raw.expose()`, so the untrimmed copy is wiped too.
pub fn validate_api_key(raw: &str) -> Result<SecretValue, KeychainError> {
    let key = raw.trim();
    if !(API_KEY_MIN..=API_KEY_MAX).contains(&key.chars().count()) {
        return Err(KeychainError::ApiKeyLength);
    }
    if !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(KeychainError::ApiKeyCharacters);
    }
    Ok(SecretValue::new(key))
}

/// Accounts are `<kind>:<name>` in lowercase ASCII (`provider:openai`, `audit:anchor`).
fn validate_account(account: &str) -> Result<(), KeychainError> {
    let charset_ok = account.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ':' | '_' | '-' | '.')
    });
    let shape_ok = account
        .split_once(':')
        .is_some_and(|(kind, name)| !kind.is_empty() && !name.is_empty());
    if charset_ok && shape_ok && account.len() <= ACCOUNT_MAX {
        Ok(())
    } else {
        Err(KeychainError::InvalidAccount)
    }
}

/// Generic-password items in the user's login keychain.
#[derive(Debug, Clone)]
pub struct KeychainStore {
    service: String,
}

impl KeychainStore {
    /// The production store (service [`KEYCHAIN_SERVICE`]).
    pub fn hamza() -> Self {
        KeychainStore {
            service: KEYCHAIN_SERVICE.to_owned(),
        }
    }

    /// A store under another service name (tests use `ai.hamza.desktop.test.<random>`).
    pub fn with_service(service: &str) -> Result<Self, KeychainError> {
        let ok = !service.is_empty()
            && service.len() <= 128
            && service
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        if ok {
            Ok(KeychainStore {
                service: service.to_owned(),
            })
        } else {
            Err(KeychainError::InvalidService)
        }
    }

    pub fn service(&self) -> &str {
        &self.service
    }
}

impl SecretStore for KeychainStore {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        validate_account(account)?;
        set_generic_password(&self.service, account, value.expose().as_bytes())
            .map_err(KeychainError::from_os)
    }

    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        validate_account(account)?;
        match generic_password(PasswordOptions::new_generic_password(
            &self.service,
            account,
        )) {
            Ok(bytes) => SecretValue::from_bytes(bytes).map(Some),
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(e) => Err(KeychainError::from_os(e)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        validate_account(account)?;
        match delete_generic_password(&self.service, account) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            Err(e) => Err(KeychainError::from_os(e)),
        }
    }

    fn exists(&self, account: &str) -> Result<bool, KeychainError> {
        validate_account(account)?;
        // Attributes only: no secret data is read, so no access prompt for the data.
        let found = ItemSearchOptions::new()
            .class(ItemClass::generic_password())
            .service(&self.service)
            .account(account)
            .load_attributes(true)
            .limit(1)
            .search();
        match found {
            Ok(items) => Ok(!items.is_empty()),
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(false),
            Err(e) => Err(KeychainError::from_os(e)),
        }
    }
}

/// Account of the single Keychain item that holds every HAMZA secret.
pub const VAULT_ACCOUNT: &str = "vault:main";

/// All secrets in ONE Keychain item, read once per launch and kept in memory.
///
/// Why: every Keychain read or write of an item made by another build of the app makes macOS
/// ask for the login password. With one item and a memory cache, HAMZA asks at most once per
/// launch (and never, once "Always Allow" was given to a stably signed build), instead of once
/// per provider key per request and on every audit record.
///
/// Secrets stored by older versions as separate items are moved into the vault the first time
/// they are looked up (read, written into the vault, verified, then the old item is removed).
pub struct VaultStore<S: SecretStore> {
    backend: S,
    state: Mutex<VaultState>,
}

#[derive(Default)]
struct VaultState {
    /// `None` until the vault item was read.
    items: Option<HashMap<String, SecretValue>>,
    /// Accounts already looked up as old separate items in this process.
    legacy_checked: std::collections::HashSet<String>,
}

impl<S: SecretStore> fmt::Debug for VaultStore<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultStore([redacted])")
    }
}

impl<S: SecretStore> VaultStore<S> {
    pub fn new(backend: S) -> Self {
        Self {
            backend,
            state: Mutex::new(VaultState::default()),
        }
    }

    fn decode(raw: &SecretValue) -> Result<HashMap<String, SecretValue>, KeychainError> {
        let mut map: HashMap<String, String> =
            serde_json::from_str(raw.expose()).map_err(|_| KeychainError::NotUtf8)?;
        Ok(map.drain().map(|(k, v)| (k, SecretValue::new(v))).collect())
    }

    fn encode(items: &HashMap<String, SecretValue>) -> SecretValue {
        let map: std::collections::BTreeMap<&str, &str> = items
            .iter()
            .map(|(k, v)| (k.as_str(), v.expose()))
            .collect();
        // Serializing a map of strings cannot fail.
        SecretValue::new(serde_json::to_string(&map).unwrap_or_default())
    }

    /// Run `f` on the loaded vault (reading the Keychain item the first time).
    fn with_items<T>(
        &self,
        f: impl FnOnce(&mut VaultState, &S) -> Result<T, KeychainError>,
    ) -> Result<T, KeychainError> {
        let mut state = self.state.lock().map_err(|_| KeychainError::Poisoned)?;
        if state.items.is_none() {
            let items = match self.backend.get(VAULT_ACCOUNT)? {
                Some(raw) => Self::decode(&raw)?,
                None => HashMap::new(),
            };
            state.items = Some(items);
        }
        f(&mut state, &self.backend)
    }

    fn save(backend: &S, items: &HashMap<String, SecretValue>) -> Result<(), KeychainError> {
        if items.is_empty() {
            backend.delete(VAULT_ACCOUNT)
        } else {
            backend.set(VAULT_ACCOUNT, &Self::encode(items))
        }
    }

    /// Move an old separate item into the vault, once per account per process.
    fn migrate(state: &mut VaultState, backend: &S, account: &str) -> Result<(), KeychainError> {
        if !state.legacy_checked.insert(account.to_owned()) {
            return Ok(());
        }
        let has_it = state
            .items
            .as_ref()
            .is_some_and(|i| i.contains_key(account));
        // `exists` reads attributes only: no password prompt when there is nothing to move.
        if has_it || !backend.exists(account)? {
            return Ok(());
        }
        let Some(value) = backend.get(account)? else {
            return Ok(());
        };
        let items = state.items.get_or_insert_with(HashMap::new);
        items.insert(account.to_owned(), value.clone());
        Self::save(backend, items)?;
        // Remove the old copy only after the vault verifiably holds it.
        let stored = backend
            .get(VAULT_ACCOUNT)?
            .map(|raw| Self::decode(&raw))
            .transpose()?
            .and_then(|m| m.get(account).map(|v| v.expose() == value.expose()));
        if stored == Some(true) {
            backend.delete(account)?;
        }
        Ok(())
    }
}

impl<S: SecretStore> SecretStore for VaultStore<S> {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        validate_account(account)?;
        self.with_items(|state, backend| {
            let items = state.items.get_or_insert_with(HashMap::new);
            let unchanged = items
                .get(account)
                .is_some_and(|v| v.expose() == value.expose());
            if unchanged {
                return Ok(());
            }
            items.insert(account.to_owned(), value.clone());
            Self::save(backend, items)?;
            // A value written now replaces any old separate item (checked once per account).
            if state.legacy_checked.insert(account.to_owned()) {
                backend.delete(account)?;
            }
            Ok(())
        })
    }

    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        validate_account(account)?;
        self.with_items(|state, backend| {
            Self::migrate(state, backend, account)?;
            Ok(state.items.as_ref().and_then(|i| i.get(account).cloned()))
        })
    }

    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        validate_account(account)?;
        self.with_items(|state, backend| {
            state.legacy_checked.insert(account.to_owned());
            let items = state.items.get_or_insert_with(HashMap::new);
            if items.remove(account).is_some() {
                Self::save(backend, items)?;
            }
            backend.delete(account)
        })
    }

    fn exists(&self, account: &str) -> Result<bool, KeychainError> {
        validate_account(account)?;
        self.with_items(|state, backend| {
            Self::migrate(state, backend, account)?;
            Ok(state
                .items
                .as_ref()
                .is_some_and(|i| i.contains_key(account)))
        })
    }
}

/// In-memory secret store for tests (and core unit tests).
#[derive(Default)]
pub struct MemorySecretStore {
    items: Mutex<HashMap<String, SecretValue>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl fmt::Debug for MemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MemorySecretStore([redacted])")
    }
}

impl SecretStore for MemorySecretStore {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        validate_account(account)?;
        let mut items = self.items.lock().map_err(|_| KeychainError::Poisoned)?;
        items.insert(account.to_owned(), value.clone());
        Ok(())
    }

    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        validate_account(account)?;
        let items = self.items.lock().map_err(|_| KeychainError::Poisoned)?;
        Ok(items.get(account).cloned())
    }

    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        validate_account(account)?;
        let mut items = self.items.lock().map_err(|_| KeychainError::Poisoned)?;
        items.remove(account);
        Ok(())
    }

    fn exists(&self, account: &str) -> Result<bool, KeychainError> {
        validate_account(account)?;
        let items = self.items.lock().map_err(|_| KeychainError::Poisoned)?;
        Ok(items.contains_key(account))
    }
}

/// [`AnchorStore`] backed by a [`SecretStore`]: the anchor is kept as `<seq>:<hash>` under
/// [`AUDIT_ANCHOR_ACCOUNT`].
#[derive(Debug, Clone)]
pub struct SecretAnchorStore<S: SecretStore> {
    secrets: S,
}

impl<S: SecretStore> SecretAnchorStore<S> {
    pub fn new(secrets: S) -> Self {
        SecretAnchorStore { secrets }
    }
}

impl<S: SecretStore> AnchorStore for SecretAnchorStore<S> {
    fn load(&self) -> Result<Option<Anchor>, AnchorError> {
        let value = self
            .secrets
            .get(AUDIT_ANCHOR_ACCOUNT)
            .map_err(|e| AnchorError::Unavailable(e.to_string()))?;
        value.map(|v| Anchor::decode(v.expose())).transpose()
    }

    fn store(&self, anchor: &Anchor) -> Result<(), AnchorError> {
        self.secrets
            .set(AUDIT_ANCHOR_ACCOUNT, &SecretValue::new(anchor.encode()))
            .map_err(|e| AnchorError::Unavailable(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "sk-test-0123456789abcdef";

    #[test]
    fn secret_value_is_redacted_in_debug_and_display() {
        let v = SecretValue::new(KEY);
        assert_eq!(format!("{v:?}"), "SecretValue([redacted])");
        assert_eq!(format!("{v}"), "[redacted]");
        assert!(!format!("{v:?} {v} {:?}", Some(&v)).contains("sk-test"));
        assert_eq!(v.expose(), KEY);
    }

    #[test]
    fn errors_never_contain_the_secret() {
        let long = "x".repeat(600);
        for raw in [
            "short",
            long.as_str(),
            "sk-test with space",
            "sk-test\u{7}bell",
        ] {
            let e = validate_api_key(raw).unwrap_err();
            let shown = format!("{e} {e:?}");
            assert!(!shown.contains(raw), "{shown}");
        }
    }

    #[test]
    fn provider_account_validates_ids() {
        assert_eq!(provider_account("openai").unwrap(), "provider:openai");
        assert_eq!(
            provider_account("open-router_2").unwrap(),
            "provider:open-router_2"
        );
        assert_eq!(provider_account("0x").unwrap(), "provider:0x");
        for bad in [
            "",
            "a",
            "-openai",
            "_x",
            "OpenAI",
            "open ai",
            "open:ai",
            "ünï",
            &"a".repeat(33),
        ] {
            assert_eq!(
                provider_account(bad),
                Err(KeychainError::InvalidProviderId),
                "{bad:?}"
            );
        }
        assert!(provider_account(&"a".repeat(32)).is_ok());
    }

    #[test]
    fn api_key_validation_trims_and_rejects_bad_input() {
        assert_eq!(
            validate_api_key("  sk-abc12345\n").unwrap().expose(),
            "sk-abc12345"
        );
        assert_eq!(
            validate_api_key("1234567").err(),
            Some(KeychainError::ApiKeyLength)
        );
        assert!(validate_api_key("12345678").is_ok());
        assert!(validate_api_key(&"k".repeat(512)).is_ok());
        assert_eq!(
            validate_api_key(&"k".repeat(513)).err(),
            Some(KeychainError::ApiKeyLength)
        );
        assert_eq!(
            validate_api_key("   ").err(),
            Some(KeychainError::ApiKeyLength)
        );
        assert_eq!(
            validate_api_key("sk-abc 12345").err(),
            Some(KeychainError::ApiKeyCharacters)
        );
        assert_eq!(
            validate_api_key("sk-abc\t12345").err(),
            Some(KeychainError::ApiKeyCharacters)
        );
        assert_eq!(
            validate_api_key("sk-abc\u{0}12345").err(),
            Some(KeychainError::ApiKeyCharacters)
        );
        assert_eq!(
            validate_api_key("sk-abc\u{200b}12345").err(),
            Some(KeychainError::ApiKeyCharacters)
        );
        assert_eq!(
            validate_api_key("sk-abc\u{a0}12345").err(),
            Some(KeychainError::ApiKeyCharacters)
        );
    }

    #[test]
    fn account_names_are_validated() {
        let store = MemorySecretStore::new();
        let v = SecretValue::new(KEY);
        for bad in [
            "",
            "openai",
            ":x",
            "x:",
            "Provider:x",
            "provider:a b",
            &"p:".repeat(40),
        ] {
            assert_eq!(
                store.set(bad, &v),
                Err(KeychainError::InvalidAccount),
                "{bad:?}"
            );
            assert_eq!(store.get(bad).err(), Some(KeychainError::InvalidAccount));
        }
        assert!(store.set(AUDIT_ANCHOR_ACCOUNT, &v).is_ok());
    }

    #[test]
    fn invalid_service_names_are_rejected() {
        assert!(KeychainStore::with_service("").is_err());
        assert!(KeychainStore::with_service("ai hamza").is_err());
        assert_eq!(KeychainStore::hamza().service(), KEYCHAIN_SERVICE);
        assert!(KeychainStore::with_service("ai.hamza.desktop.test.abc123").is_ok());
    }

    fn exercise_store(store: &dyn SecretStore, account: &str) {
        assert_eq!(store.exists(account), Ok(false));
        assert!(store.get(account).unwrap().is_none());
        store.set(account, &SecretValue::new(KEY)).unwrap();
        assert_eq!(store.exists(account), Ok(true));
        assert_eq!(store.get(account).unwrap().unwrap().expose(), KEY);
        store
            .set(account, &SecretValue::new("sk-rotated-987654321"))
            .unwrap();
        assert_eq!(
            store.get(account).unwrap().unwrap().expose(),
            "sk-rotated-987654321"
        );
        store.delete(account).unwrap();
        assert_eq!(store.exists(account), Ok(false));
        assert!(store.get(account).unwrap().is_none());
        // Deleting again is not an error.
        store.delete(account).unwrap();
    }

    /// Counts backend calls, to prove the vault reads the Keychain once.
    #[derive(Default)]
    struct Counting {
        inner: MemorySecretStore,
        gets: std::sync::atomic::AtomicUsize,
        sets: std::sync::atomic::AtomicUsize,
    }
    impl SecretStore for Counting {
        fn set(&self, a: &str, v: &SecretValue) -> Result<(), KeychainError> {
            self.sets.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.inner.set(a, v)
        }
        fn get(&self, a: &str) -> Result<Option<SecretValue>, KeychainError> {
            self.gets.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.inner.get(a)
        }
        fn delete(&self, a: &str) -> Result<(), KeychainError> {
            self.inner.delete(a)
        }
        fn exists(&self, a: &str) -> Result<bool, KeychainError> {
            self.inner.exists(a)
        }
    }

    #[test]
    fn vault_reads_the_keychain_once_and_moves_old_items_into_one() {
        let backend = Arc::new(Counting::default());
        // Two keys saved by an older version as separate items.
        backend
            .inner
            .set("provider:gemini", &SecretValue::new(KEY))
            .unwrap();
        backend
            .inner
            .set("audit:anchor", &SecretValue::new("7:abc"))
            .unwrap();

        let v = VaultStore::new(backend.clone());
        assert_eq!(v.get("provider:gemini").unwrap().unwrap().expose(), KEY);
        assert!(v.exists("audit:anchor").unwrap());
        assert!(!v.exists("provider:groq").unwrap());
        // Old items are gone; the vault holds both.
        assert!(!backend.inner.exists("provider:gemini").unwrap());
        assert!(!backend.inner.exists("audit:anchor").unwrap());
        assert!(backend.inner.exists(VAULT_ACCOUNT).unwrap());

        // Many lookups later: no more Keychain reads.
        let gets = backend.gets.load(std::sync::atomic::Ordering::SeqCst);
        for _ in 0..50 {
            assert!(v.exists("provider:gemini").unwrap());
            v.get("audit:anchor").unwrap();
            assert!(!v.exists("provider:groq").unwrap());
        }
        assert_eq!(backend.gets.load(std::sync::atomic::Ordering::SeqCst), gets);

        // Writes update the one item; an unchanged value is not rewritten.
        v.set("provider:groq", &SecretValue::new("gsk-0123456789"))
            .unwrap();
        let sets = backend.sets.load(std::sync::atomic::Ordering::SeqCst);
        v.set("provider:groq", &SecretValue::new("gsk-0123456789"))
            .unwrap();
        assert_eq!(backend.sets.load(std::sync::atomic::Ordering::SeqCst), sets);
        v.delete("provider:gemini").unwrap();

        // A new process (new vault over the same Keychain) sees the same state in one read.
        let v2 = VaultStore::new(backend.clone());
        assert!(v2.get("provider:gemini").unwrap().is_none());
        assert_eq!(
            v2.get("provider:groq").unwrap().unwrap().expose(),
            "gsk-0123456789"
        );
        assert_eq!(v2.get("audit:anchor").unwrap().unwrap().expose(), "7:abc");
        exercise_store(&v2, "provider:test");
        assert!(format!("{v2:?}").contains("redacted"));
    }

    #[test]
    fn memory_store_set_get_rotate_delete() {
        exercise_store(&MemorySecretStore::new(), "provider:openai");
    }

    #[test]
    fn arc_dyn_store_works() {
        let shared: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::new());
        exercise_store(&shared, "provider:anthropic");
    }

    #[test]
    fn secret_anchor_store_round_trips() {
        let secrets = Arc::new(MemorySecretStore::new());
        let anchors = SecretAnchorStore::new(Arc::clone(&secrets));
        assert_eq!(anchors.load().unwrap(), None);
        let a = Anchor {
            seq: 7,
            hash: "0f".repeat(32),
        };
        anchors.store(&a).unwrap();
        assert_eq!(anchors.load().unwrap(), Some(a.clone()));
        assert_eq!(
            secrets.get(AUDIT_ANCHOR_ACCOUNT).unwrap().unwrap().expose(),
            a.encode()
        );
    }

    #[test]
    fn secret_anchor_store_rejects_malformed_anchor() {
        let secrets = Arc::new(MemorySecretStore::new());
        secrets
            .set(AUDIT_ANCHOR_ACCOUNT, &SecretValue::new("garbage"))
            .unwrap();
        let anchors = SecretAnchorStore::new(secrets);
        assert!(matches!(anchors.load(), Err(AnchorError::Malformed)));
    }

    #[test]
    fn secret_anchor_store_drives_anchored_audit_log() {
        use hamza_audit::{AnchorUpdate, AnchoredChainStatus, AuditDecision, AuditEntry, AuditLog};
        let db = hamza_db::Database::open_in_memory().unwrap();
        let anchors = SecretAnchorStore::new(MemorySecretStore::new());
        let log = AuditLog::new(db.conn());
        let entry = AuditEntry {
            ts: 1,
            task_id: None,
            actor: "test".into(),
            capability: "core.start".into(),
            targets: vec![],
            risk: "READ_ONLY".into(),
            decision: AuditDecision::Auto,
            approved_by: None,
            outcome: "ok".into(),
            detail: None,
        };
        for _ in 0..3 {
            let r = log.append_anchored(&entry, &anchors).unwrap();
            assert!(matches!(r.anchor, AnchorUpdate::Advanced));
        }
        assert_eq!(
            log.verify_chain_anchored(&anchors).unwrap(),
            AnchoredChainStatus::Valid {
                records: 3,
                anchored_seq: 3
            }
        );
    }

    // ---- Real login keychain. Run explicitly: cargo test -p hamza-core keychain -- --ignored

    /// Unique test service; every item under it is deleted on drop, even if the test panics.
    struct TestKeychain {
        store: KeychainStore,
        accounts: Vec<&'static str>,
    }

    impl TestKeychain {
        fn new(accounts: Vec<&'static str>) -> Self {
            use std::hash::{BuildHasher, RandomState};
            use std::time::{SystemTime, UNIX_EPOCH};
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let rand = RandomState::new().hash_one((nanos, std::process::id()));
            let service = format!("{KEYCHAIN_SERVICE}.test.{rand:016x}");
            TestKeychain {
                store: KeychainStore::with_service(&service).unwrap(),
                accounts,
            }
        }
    }

    impl Drop for TestKeychain {
        fn drop(&mut self) {
            for a in &self.accounts {
                let _ = self.store.delete(a);
            }
        }
    }

    #[test]
    #[ignore = "touches the real login keychain"]
    fn keychain_store_set_get_rotate_delete() {
        let kc = TestKeychain::new(vec!["provider:hamza-test"]);
        exercise_store(&kc.store, "provider:hamza-test");
    }

    #[test]
    #[ignore = "touches the real login keychain"]
    fn keychain_anchor_store_round_trips_and_cleans_up() {
        let kc = TestKeychain::new(vec![AUDIT_ANCHOR_ACCOUNT]);
        let anchors = SecretAnchorStore::new(kc.store.clone());
        assert_eq!(anchors.load().unwrap(), None);
        let a = Anchor {
            seq: 3,
            hash: "ab".repeat(32),
        };
        anchors.store(&a).unwrap();
        assert_eq!(anchors.load().unwrap(), Some(a));
        kc.store.delete(AUDIT_ANCHOR_ACCOUNT).unwrap();
        assert_eq!(kc.store.exists(AUDIT_ANCHOR_ACCOUNT), Ok(false));
    }
}

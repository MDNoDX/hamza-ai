//! [`KeychainStore`] on Windows: generic credentials in the user's Credential Manager, encrypted
//! by Windows for that user and kept on this PC only.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use keyring_core::{CredentialStore, Entry, Error};
use windows_native_keyring_store::Store;

use crate::keychain::{KeychainError, KeychainStore, SecretStore, SecretValue, validate_account};

/// The credential API does not order calls from several threads.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Says what failed without the error's own text, which may hold bytes of the secret.
fn failed(e: &Error) -> KeychainError {
    let message = match e {
        Error::NoStorageAccess(_) => return KeychainError::Denied { code: 0 },
        Error::PlatformFailure(cause) => cause.to_string(),
        Error::TooLong(..) => "the secret is too long for the Credential Manager".into(),
        _ => "the Credential Manager refused the request".into(),
    };
    KeychainError::Os { code: 0, message }
}

fn entry(
    store: &KeychainStore,
    account: &str,
) -> Result<(MutexGuard<'static, ()>, Entry), KeychainError> {
    validate_account(account)?;
    let guard = ONE_AT_A_TIME.lock().map_err(|_| KeychainError::Poisoned)?;
    let backend: Arc<CredentialStore> = Store::new().map_err(|e| failed(&e))?;
    let local = HashMap::from([("persistence", "Local")]);
    let entry = Entry::new_in_store_with_modifiers(&backend, store.service(), account, &local)
        .map_err(|e| failed(&e))?;
    Ok((guard, entry))
}

impl SecretStore for KeychainStore {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        let (_guard, entry) = entry(self, account)?;
        entry
            .set_secret(value.expose().as_bytes())
            .map_err(|e| failed(&e))
    }

    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        let (_guard, entry) = entry(self, account)?;
        match entry.get_secret() {
            Ok(bytes) => SecretValue::from_bytes(bytes).map(Some),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(failed(&e)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        let (_guard, entry) = entry(self, account)?;
        match entry.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(failed(&e)),
        }
    }

    fn exists(&self, account: &str) -> Result<bool, KeychainError> {
        self.get(account).map(|v| v.is_some())
    }
}

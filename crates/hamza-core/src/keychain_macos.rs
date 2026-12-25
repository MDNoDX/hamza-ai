//! [`KeychainStore`] on macOS: generic-password items in the login keychain.

use security_framework::item::{ItemClass, ItemSearchOptions};
use security_framework::passwords::{
    PasswordOptions, delete_generic_password, generic_password, set_generic_password,
};

use crate::keychain::{KeychainError, KeychainStore, SecretStore, SecretValue, validate_account};

// OSStatus codes (Security/SecBase.h).
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_USER_CANCELED: i32 = -128;
const ERR_SEC_AUTH_FAILED: i32 = -25293;
const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25308;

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

impl SecretStore for KeychainStore {
    fn set(&self, account: &str, value: &SecretValue) -> Result<(), KeychainError> {
        validate_account(account)?;
        set_generic_password(self.service(), account, value.expose().as_bytes())
            .map_err(KeychainError::from_os)
    }

    fn get(&self, account: &str) -> Result<Option<SecretValue>, KeychainError> {
        validate_account(account)?;
        match generic_password(PasswordOptions::new_generic_password(
            self.service(),
            account,
        )) {
            Ok(bytes) => SecretValue::from_bytes(bytes).map(Some),
            Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(e) => Err(KeychainError::from_os(e)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), KeychainError> {
        validate_account(account)?;
        match delete_generic_password(self.service(), account) {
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
            .service(self.service())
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

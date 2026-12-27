//! Where the session is between two starts: the system's keychain (Keychain on macOS, Credential Manager on Windows,
//! the Secret Service on Linux). A computer without one keeps nothing, and the person connects again at the next start.

use crate::Session;
use keyring_core::{CredentialStore, Entry, Error};
use std::sync::{Arc, LazyLock};

const SERVICE: &str = "Open Workspace";
const ACCOUNT: &str = "session";

/// The keychain did not take or give the session. Its own message may name an entry, so it is not passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// The system's own store, opened when it is first asked for.
static STORE: LazyLock<Option<Arc<CredentialStore>>> = LazyLock::new(|| {
    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::Store;
    #[cfg(windows)]
    use windows_native_keyring_store::Store;
    #[cfg(target_os = "linux")]
    use zbus_secret_service_keyring_store::Store;
    let store: Arc<CredentialStore> = Store::new().ok()?;
    Some(store)
});

fn entry(account: &str) -> Result<Entry, Unavailable> {
    let store = STORE.as_ref().ok_or(Unavailable)?;
    Entry::new_in_store(store, SERVICE, account).map_err(|_| Unavailable)
}
fn forget(account: &str) -> Result<(), Unavailable> {
    match entry(account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err(Unavailable),
    }
}

/// Where a session is kept. The application asks it; a test gives it a place of its own.
pub trait Vault: Send + Sync {
    fn keep(&self, session: &Session) -> Result<(), Unavailable>;
    fn kept(&self) -> Result<Option<Session>, Unavailable>;
    fn forget(&self) -> Result<(), Unavailable>;
}

/// The keychain of the system the client runs on.
pub struct Keychain;

impl Vault for Keychain {
    fn keep(&self, session: &Session) -> Result<(), Unavailable> {
        entry(ACCOUNT)?
            .set_password(&session.to_kept())
            .map_err(|_| Unavailable)
    }

    /// One this version cannot read is none.
    fn kept(&self) -> Result<Option<Session>, Unavailable> {
        match entry(ACCOUNT)?.get_password() {
            Ok(kept) => Ok(Session::from_kept(&kept)),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(Unavailable),
        }
    }

    fn forget(&self) -> Result<(), Unavailable> {
        forget(ACCOUNT)
    }
}

/// Other secrets of this computer, each under a name of its own, such as the key of a connected agent program. A name
/// is no secret, and never that of the session.
pub trait Secrets: Send + Sync {
    fn keep(&self, name: &str, secret: &str) -> Result<(), Unavailable>;
    fn kept(&self, name: &str) -> Result<Option<String>, Unavailable>;
    fn forget(&self, name: &str) -> Result<(), Unavailable>;
}

impl Secrets for Keychain {
    fn keep(&self, name: &str, secret: &str) -> Result<(), Unavailable> {
        entry(name)?.set_password(secret).map_err(|_| Unavailable)
    }
    fn kept(&self, name: &str) -> Result<Option<String>, Unavailable> {
        match entry(name)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(Unavailable),
        }
    }
    fn forget(&self, name: &str) -> Result<(), Unavailable> {
        forget(name)
    }
}

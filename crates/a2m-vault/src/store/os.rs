//! The operating system's key store: Credential Manager on Windows, the
//! Keychain on macOS, and the Secret Service on a Linux desktop.
//!
//! The store holds one entry per installation: the root and its identifier.
//! Keys are wrapped in memory under that root. The outside crates that reach
//! each store are synchronous, so every call to them runs on a blocking
//! thread.
//!
//! None of these stores can write an entry only when there is none, so the
//! root is made under the creation lock (see `creation.rs`), and a key is
//! always wrapped under the root the store holds at that moment.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use a2m_core::Failure;
use keyring_core::{CredentialStore, Entry, Error};
use zeroize::Zeroizing;

use super::creation::{self, CreationLock};
use super::{BoxFuture, KeyStore, LocalRoot, StoreDescription, StoreHealth, StoreStrength};
use crate::failure;
use crate::material::{KeyMaterial, OsRandom, RandomSource, Wrapped};
use crate::names::{Binding, InstallationName};

/// The service name every entry of this product carries in the key store.
const SERVICE: &str = "anything2mcp";

/// The root back end over the operating system's key store.
pub struct OsKeyStore {
    name: &'static str,
    entry: Arc<Entry>,
    root: Mutex<Option<Arc<LocalRoot>>>,
    random: Arc<dyn RandomSource>,
    /// The file two engines lock, one at a time, to make the root.
    creation_lock: PathBuf,
}

impl OsKeyStore {
    /// Whether this build has a back end for the operating system's key
    /// store of the system it was built for: Windows and macOS. On every
    /// other system [`OsKeyStore::open`] answers `busy`/`key_store_unreachable`
    /// (decision 0123). It is the same `cfg` that chooses the back end, so
    /// it is a fact of the build, never a guess made at run time.
    pub const IN_THIS_BUILD: bool = cfg!(any(target_os = "macos", target_os = "windows"));

    /// Connects to this machine's key store and names the installation's
    /// entry in it. Nothing is read or written yet.
    ///
    /// # Errors
    ///
    /// `busy`/`key_store_unreachable` when this machine has no key store this
    /// build can reach, as on Linux (decision 0123), or when the store does not
    /// answer.
    pub async fn open(installation: &InstallationName) -> Result<Self, Failure> {
        let (name, store) = blocking(platform_store).await??;
        let lock = creation::lock_file_for("root", installation.as_str());
        Self::over(name, store, installation, Arc::new(OsRandom), lock).await
    }

    /// The same back end over any credential store of the outside crate
    /// family. Tests use it with that family's in-memory store.
    pub(crate) async fn over(
        name: &'static str,
        store: Arc<CredentialStore>,
        installation: &InstallationName,
        random: Arc<dyn RandomSource>,
        creation_lock: PathBuf,
    ) -> Result<Self, Failure> {
        let user = installation.as_str().to_owned();
        let entry = blocking(move || store.build(SERVICE, &user, None))
            .await?
            .map_err(|error| store_failure(&error))?;
        Ok(Self {
            name,
            entry: Arc::new(entry),
            root: Mutex::new(None),
            random,
            creation_lock,
        })
    }

    fn cached(&self) -> Option<Arc<LocalRoot>> {
        self.root
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn cache(&self, root: LocalRoot) -> Arc<LocalRoot> {
        let root = Arc::new(root);
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&root));
        root
    }

    /// Reads the entry. `Ok(None)` when the store answers and has no entry.
    async fn read(&self) -> Result<Option<LocalRoot>, Failure> {
        let entry = Arc::clone(&self.entry);
        let read = blocking(move || entry.get_secret().map(Zeroizing::new)).await?;
        match read {
            Ok(bytes) => LocalRoot::from_entry(&bytes).map(Some).ok_or_else(|| {
                failure::unreachable(
                    "its entry for this installation is not a root this engine can read",
                )
            }),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(store_failure(&error)),
        }
    }

    /// The root, read from the store the first time and kept in memory after.
    async fn root(&self) -> Result<Option<Arc<LocalRoot>>, Failure> {
        if let Some(root) = self.cached() {
            return Ok(Some(root));
        }
        Ok(self.read().await?.map(|root| self.cache(root)))
    }

    /// The root to wrap a key under: the one the store holds now, made and
    /// written when the store holds none.
    ///
    /// The store is read each time, and the root in memory is not trusted
    /// here: a key wrapped under a root that is no longer the store's would
    /// open until this process ends and never again. Keys are wrapped
    /// rarely, once for each workspace and once for the digest key.
    ///
    /// A new root is made under the creation lock. The engine that holds it
    /// reads the store again and writes only when it is still empty, so two
    /// engines that start at the same moment end with one root: the second
    /// reads what the first wrote.
    async fn root_or_new(&self) -> Result<Arc<LocalRoot>, Failure> {
        if let Some(root) = self.read().await? {
            return Ok(self.cache(root));
        }
        let lock = self.creation_lock.clone();
        let held = blocking(move || CreationLock::take(&lock))
            .await?
            .map_err(|_| {
                failure::unreachable("the lock that guards making its root key could not be taken")
            })?;
        let root = match self.read().await? {
            Some(root) => root,
            None => {
                let made = LocalRoot::generate(self.random.as_ref())?;
                let bytes = made.to_entry();
                let entry = Arc::clone(&self.entry);
                blocking(move || entry.set_secret(&bytes))
                    .await?
                    .map_err(|error| store_failure(&error))?;
                // What the store now holds is the root, whatever was just
                // written: every engine goes by the store.
                self.read().await?.ok_or_else(failure::entry_missing)?
            }
        };
        drop(held);
        Ok(self.cache(root))
    }

    /// Removes the installation's entry from the store.
    #[cfg(test)]
    pub(crate) async fn delete_entry(&self) -> Result<(), Failure> {
        let entry = Arc::clone(&self.entry);
        let deleted = blocking(move || entry.delete_credential()).await?;
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = None;
        match deleted {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(store_failure(&error)),
        }
    }
}

impl KeyStore for OsKeyStore {
    fn describe(&self) -> StoreDescription {
        StoreDescription {
            name: self.name.to_owned(),
            strength: StoreStrength::OsStore,
        }
    }

    fn wrap<'a>(
        &'a self,
        key: &'a KeyMaterial,
        bound_to: &'a Binding,
    ) -> BoxFuture<'a, Result<Wrapped, Failure>> {
        Box::pin(async move {
            self.root_or_new()
                .await?
                .wrap(key, bound_to, self.random.as_ref())
        })
    }

    fn unwrap<'a>(
        &'a self,
        wrapped: &'a Wrapped,
        bound_to: &'a Binding,
    ) -> BoxFuture<'a, Result<KeyMaterial, Failure>> {
        Box::pin(async move {
            self.root()
                .await?
                .ok_or_else(failure::entry_missing)?
                .unwrap(wrapped, bound_to, failure::entry_missing)
        })
    }

    fn health(&self) -> BoxFuture<'_, StoreHealth> {
        Box::pin(async move {
            match self.read().await {
                Ok(Some(_)) => StoreHealth::Ok,
                Ok(None) => StoreHealth::EntryMissing,
                Err(_) => StoreHealth::Unreachable,
            }
        })
    }
}

/// Runs a synchronous key-store call off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    call: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(call)
        .await
        .map_err(|_| failure::unreachable("the call to it did not finish"))
}

/// A failure for an error of the outside key-store crates. Only the kind of
/// error is used: its text and any bytes it carries are dropped unread.
pub(super) fn store_failure(error: &Error) -> Failure {
    match error {
        Error::NoEntry => failure::entry_missing(),
        Error::NoStorageAccess(_) => failure::unreachable("it is locked or refused access"),
        Error::PlatformFailure(_) => {
            failure::unreachable("the operating system reported a failure")
        }
        _ => failure::unreachable("it refused the request"),
    }
}

#[cfg(target_os = "macos")]
pub(super) fn platform_store() -> Result<(&'static str, Arc<CredentialStore>), Failure> {
    let store: Arc<CredentialStore> = apple_native_keyring_store::keychain::Store::new()
        .map_err(|error| store_failure(&error))?;
    Ok(("macOS Keychain", store))
}

#[cfg(target_os = "windows")]
pub(super) fn platform_store() -> Result<(&'static str, Arc<CredentialStore>), Failure> {
    let store: Arc<CredentialStore> =
        windows_native_keyring_store::Store::new().map_err(|error| store_failure(&error))?;
    Ok(("Windows Credential Manager", store))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) fn platform_store() -> Result<(&'static str, Arc<CredentialStore>), Failure> {
    Err(failure::unreachable(
        "this build has no operating-system key store for this machine",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::{KeyId, KeyRotationNumber, Layer};
    use crate::store::creation::tests::Folder;

    fn binding() -> Binding {
        Binding {
            key: KeyId::root(),
            layer: Layer::Workspace,
            rotation: KeyRotationNumber::FIRST,
        }
    }

    /// A back end over `store`, whose creation lock is a file in `folder`
    /// named for the installation, as the real one is.
    async fn over(store: &Arc<CredentialStore>, folder: &Folder, installation: &str) -> OsKeyStore {
        OsKeyStore::over(
            "test store",
            Arc::clone(store),
            &InstallationName::new(installation).unwrap(),
            Arc::new(OsRandom),
            folder.0.join(format!("{installation}.lock")),
        )
        .await
        .unwrap()
    }

    /// The back end's own logic, against the outside crate family's
    /// in-memory store, which runs on every machine.
    #[tokio::test]
    async fn the_root_lives_in_the_store_and_survives_a_restart() {
        let store: Arc<CredentialStore> = keyring_core::mock::Store::new().unwrap();
        let folder = Folder::new();
        let key = KeyMaterial::generate(&OsRandom).unwrap();

        let first = over(&store, &folder, "example-installation").await;
        assert_eq!(first.health().await, StoreHealth::EntryMissing);
        let missing = first
            .unwrap(&Wrapped::from_bytes(vec![1; 90]), &binding())
            .await;
        assert_eq!(
            missing.unwrap_err().code(),
            &failure::KEY_STORE_ENTRY_MISSING
        );
        let wrapped = first.wrap(&key, &binding()).await.unwrap();
        assert_eq!(first.health().await, StoreHealth::Ok);
        assert_eq!(first.describe().strength, StoreStrength::OsStore);
        drop(first);

        // A new process: the same entry, read back from the store.
        let second = over(&store, &folder, "example-installation").await;
        let unwrapped = second.unwrap(&wrapped, &binding()).await.unwrap();
        assert_eq!(unwrapped.expose(), key.expose());

        // Another installation has another entry and another root.
        let other = over(&store, &folder, "other-installation").await;
        other.wrap(&key, &binding()).await.unwrap();
        let foreign = other.unwrap(&wrapped, &binding()).await.unwrap_err();
        assert_eq!(foreign.code(), &failure::KEY_STORE_ENTRY_MISSING);

        // The entry is removed, as when a credential store is reset.
        second.delete_entry().await.unwrap();
        assert_eq!(second.health().await, StoreHealth::EntryMissing);
        let gone = second.unwrap(&wrapped, &binding()).await.unwrap_err();
        assert_eq!(gone.code(), &failure::KEY_STORE_ENTRY_MISSING);

        // A new root is not the old one: the old key stays unreadable.
        second.wrap(&key, &binding()).await.unwrap();
        let replaced = second.unwrap(&wrapped, &binding()).await.unwrap_err();
        assert_eq!(replaced.code(), &failure::KEY_STORE_ENTRY_MISSING);
    }

    /// One entry that every engine of a round shares, in a store with no
    /// way to write an entry only when there is none, like the real ones.
    /// It makes the order of the defect certain. The first readers that find
    /// it empty all find it empty before any of them goes on: the moment at
    /// which two engines start on a fresh installation. And a second write
    /// waits until the first writer has read its own entry back.
    struct OneEntry {
        state: Mutex<EntryState>,
        changed: std::sync::Condvar,
        all_found_nothing: std::sync::Barrier,
    }

    struct EntryState {
        secret: Option<Vec<u8>>,
        /// How many readers are still to be held at the start.
        early: usize,
        writes: usize,
        read_since_the_first_write: bool,
    }

    /// A handle to the one entry: the store, and each engine's entry in it.
    struct Shared(Arc<OneEntry>);

    impl OneEntry {
        fn store(engines: usize) -> Arc<CredentialStore> {
            Arc::new(Shared(Arc::new(Self {
                state: Mutex::new(EntryState {
                    secret: None,
                    early: engines,
                    writes: 0,
                    read_since_the_first_write: false,
                }),
                changed: std::sync::Condvar::new(),
                all_found_nothing: std::sync::Barrier::new(engines),
            })))
        }
    }

    impl keyring_core::api::CredentialApi for Shared {
        fn set_secret(&self, secret: &[u8]) -> keyring_core::Result<()> {
            let mut state = self.0.state.lock().unwrap();
            while state.writes > 0 && !state.read_since_the_first_write {
                state = self.0.changed.wait(state).unwrap();
            }
            state.writes += 1;
            state.secret = Some(secret.to_vec());
            Ok(())
        }

        fn get_secret(&self) -> keyring_core::Result<Vec<u8>> {
            let held = {
                let mut state = self.0.state.lock().unwrap();
                if let Some(secret) = state.secret.clone() {
                    state.read_since_the_first_write = true;
                    self.0.changed.notify_all();
                    return Ok(secret);
                }
                let held = state.early > 0;
                state.early = state.early.saturating_sub(1);
                held
            };
            if held {
                self.0.all_found_nothing.wait();
            }
            Err(Error::NoEntry)
        }

        fn delete_credential(&self) -> keyring_core::Result<()> {
            self.0.state.lock().unwrap().secret = None;
            Ok(())
        }

        fn get_credential(
            &self,
        ) -> keyring_core::Result<Option<Arc<keyring_core::api::Credential>>> {
            Ok(None)
        }

        fn get_specifiers(&self) -> Option<(String, String)> {
            None
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn debug_fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("OneEntry")
        }
    }

    impl keyring_core::api::CredentialStoreApi for Shared {
        fn vendor(&self) -> String {
            "test".to_owned()
        }

        fn id(&self) -> String {
            "one entry".to_owned()
        }

        fn build(
            &self,
            _service: &str,
            _user: &str,
            _modifiers: Option<&std::collections::HashMap<&str, &str>>,
        ) -> keyring_core::Result<Entry> {
            Ok(Entry::new_with_credential(Arc::new(Shared(Arc::clone(
                &self.0,
            )))))
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn debug_fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("OneEntry")
        }
    }

    /// Audit finding V-1. Two engines start at once on a fresh installation:
    /// both find the key store empty before either writes. They must end
    /// with one root between them, so that what either wrapped opens for
    /// both, now and after a restart.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_engines_that_start_at_once_end_with_one_root() {
        let folder = Folder::new();
        for round in 0..8 {
            let store = OneEntry::store(2);
            let installation = format!("example-race-{round}");
            let first = Arc::new(over(&store, &folder, &installation).await);
            let second = Arc::new(over(&store, &folder, &installation).await);
            let wrap = |engine: &Arc<OsKeyStore>| {
                let engine = Arc::clone(engine);
                tokio::spawn(async move {
                    let key = KeyMaterial::generate(&OsRandom).unwrap();
                    let wrapped = engine.wrap(&key, &binding()).await.unwrap();
                    (key, wrapped)
                })
            };
            let (one, two) = (wrap(&first), wrap(&second));
            let (one, two) = (one.await.unwrap(), two.await.unwrap());

            // Each engine opens what the other wrapped, and so does an
            // engine started afterwards, which reads the store afresh.
            let later = Arc::new(over(&store, &folder, &installation).await);
            for engine in [&first, &second, &later] {
                for (key, wrapped) in [&one, &two] {
                    let unwrapped = engine.unwrap(wrapped, &binding()).await;
                    assert!(
                        unwrapped.is_ok_and(|opened| opened.expose() == key.expose()),
                        "round {round}"
                    );
                }
            }
        }
    }

    /// The real key store of this machine. Ignored by default: a headless
    /// machine has none, and a desktop may ask the person to unlock it.
    /// Run with `cargo test -p a2m-vault -- --ignored`.
    #[tokio::test]
    #[ignore = "needs an operating-system key store and may prompt"]
    async fn the_real_key_store_holds_the_root() {
        let installation = InstallationName::new("anything2mcp-vault-test").unwrap();
        let store = OsKeyStore::open(&installation).await.unwrap();
        store.delete_entry().await.unwrap();
        let key = KeyMaterial::generate(&OsRandom).unwrap();
        let wrapped = store.wrap(&key, &binding()).await.unwrap();

        let again = OsKeyStore::open(&installation).await.unwrap();
        assert_eq!(again.health().await, StoreHealth::Ok);
        let unwrapped = again.unwrap(&wrapped, &binding()).await.unwrap();
        assert_eq!(unwrapped.expose(), key.expose());
        again.delete_entry().await.unwrap();
        assert_eq!(again.health().await, StoreHealth::EntryMissing);
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[tokio::test]
    async fn a_machine_with_no_key_store_says_so() {
        let installation = InstallationName::new("example-installation").unwrap();
        let refused = OsKeyStore::open(&installation).await.err().unwrap();
        assert_eq!(refused.code(), &failure::KEY_STORE_UNREACHABLE);
    }
}

//! The host-key route: a root derived from a key of 32 bytes that the host
//! application hands to the engine at start (decision 0536).
//!
//! For an application that runs the engine for its person and already
//! keeps its own secrets in the operating system's keychain: it hands the
//! vault a key it holds instead of keeping a passphrase only to derive one.
//! The key arrives one of two ways, and never in a tool call, a request, a
//! setting's value, or a project file:
//!
//! - on the started engine's standard input (`serve --host-key-from-stdin`),
//!   from the command that starts it, or from the host itself, as 64
//!   hexadecimal digits;
//! - read by the engine from the keychain entry the person names in the
//!   installation's settings (`vault.host_key_entry`).
//!
//! The derivation is keyed BLAKE2b with a fixed personalization: the key
//! has the full strength of 32 random bytes, so nothing is gained by a slow
//! derivation or a salt, and the host can be given back the same root from
//! the same key on every start. A wrong key derives another root, whose
//! identifier no wrapped key carries: `input`/`vault_host_key_mismatch`.
//!
//! The key is a secret: it is held in wiped memory, never printed, never
//! written by the engine, and its text forms are registered with the
//! vault's redactor before anything could show them.

use std::fmt;
use std::sync::Arc;

use a2m_core::{Failure, Secret};
use blake2::Blake2bMac;
use blake2::digest::consts::U48;
use blake2::digest::{FixedOutput, Update};
use keyring_core::{CredentialStore, Error};
use zeroize::{Zeroize, Zeroizing};

use super::os::{blocking, platform_store, store_failure};
use super::{BoxFuture, KeyStore, LocalRoot, StoreDescription, StoreHealth, StoreStrength};
use crate::failure;
use crate::material::{KeyMaterial, OsRandom, RandomSource, Wrapped};
use crate::names::Binding;

/// The value of the setting `vault.backend` that chooses the host-key
/// route.
pub const BACKEND_HOST_KEY: &str = "host_key";

/// The personalization of the derivation: sixteen bytes, BLAKE2b's most,
/// that bind the root to this use and this version of it. A later
/// derivation gets another, so the same key never gives two uses one root.
const PERSONALIZATION: &[u8; 16] = b"a2m-vault-host/1";

/// What the derivation is asked for under the key.
const ROOT_LABEL: &[u8] = b"anything2mcp vault root key and identifier";

/// Whether the host-key route is chosen. The caller reads it from the
/// setting `vault.backend`, which only the installation's settings file can
/// change, and passes it here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKeyRoute {
    /// The route is off. A key given for it is refused.
    NotEnabled,
    /// The route is chosen.
    Enabled,
}

impl HostKeyRoute {
    /// The route that the value of `vault.backend` chooses: enabled for
    /// [`BACKEND_HOST_KEY`] alone. `None`, a setting nobody could read,
    /// enables nothing.
    #[must_use]
    pub fn of_backend(backend: Option<&str>) -> Self {
        if backend == Some(BACKEND_HOST_KEY) {
            Self::Enabled
        } else {
            Self::NotEnabled
        }
    }
}

/// A key of 32 bytes from the host application. It cannot be printed: its
/// `Debug` shows that it is one and nothing of it, and its bytes are wiped
/// when it is dropped.
pub struct HostKey {
    bytes: Zeroizing<[u8; HostKey::LENGTH]>,
}

impl fmt::Debug for HostKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HostKey(32 bytes, not shown)")
    }
}

impl HostKey {
    /// The number of bytes in a host key.
    pub const LENGTH: usize = 32;

    /// The key written as 64 hexadecimal digits, in either case, as it
    /// arrives on the engine's standard input or in the environment of the
    /// command that starts it. Space around the digits, such as a line's
    /// end, is left out.
    ///
    /// # Errors
    ///
    /// `input`/`vault_host_key_malformed` for anything else: fewer or more
    /// digits, or a character that is not one. The failure holds nothing of
    /// the text.
    pub fn from_hex(text: &Secret) -> Result<Self, Failure> {
        Self::of_hex(text.expose().trim().as_bytes()).ok_or_else(|| {
            failure::host_key_malformed("it is not 64 hexadecimal digits, which spell 32 bytes")
        })
    }

    /// The key as a keychain entry holds it: 32 bytes as they are, or 64
    /// hexadecimal digits written in one byte each or, as Windows stores a
    /// password, in two (UTF-16, little end first).
    ///
    /// # Errors
    ///
    /// `input`/`vault_host_key_malformed` for anything else.
    pub fn from_stored(bytes: &[u8]) -> Result<Self, Failure> {
        if let Ok(raw) = <[u8; Self::LENGTH]>::try_from(bytes) {
            return Ok(Self {
                bytes: Zeroizing::new(raw),
            });
        }
        let narrow: Zeroizing<Vec<u8>> = if bytes.len() == 4 * Self::LENGTH {
            // Two bytes for each digit, the second of each zero.
            let (pairs, _) = bytes.as_chunks::<2>();
            Zeroizing::new(
                pairs
                    .iter()
                    .map(|[low, high]| if *high == 0 { *low } else { b'!' })
                    .collect(),
            )
        } else {
            Zeroizing::new(bytes.to_vec())
        };
        let text = narrow.trim_ascii();
        Self::of_hex(text).ok_or_else(|| {
            failure::host_key_malformed(
                "the keychain entry holds neither 32 bytes nor 64 hexadecimal digits",
            )
        })
    }

    /// Reads the key from the keychain entry `entry` names, in this
    /// machine's operating-system key store: the Keychain on macOS, the
    /// Credential Manager on Windows. On a system where this build has no
    /// key store, Linux among them (decision 0123), there is nothing to
    /// read.
    ///
    /// # Errors
    ///
    /// `busy`/`key_store_unreachable` when this build has no key store
    /// here, or the store is locked or refuses; `input`/`vault_host_key_missing`
    /// when it holds no such entry; `input`/`vault_host_key_malformed` when
    /// what it holds is not a key.
    pub async fn from_keychain(entry: &HostKeyEntry) -> Result<Self, Failure> {
        let (_, store) = blocking(platform_store).await??;
        Self::from_store(store, entry).await
    }

    /// The same, from any credential store of the outside crate family.
    /// Tests use it with that family's in-memory store.
    pub(crate) async fn from_store(
        store: Arc<CredentialStore>,
        entry: &HostKeyEntry,
    ) -> Result<Self, Failure> {
        let (service, account) = (entry.service.clone(), entry.account.clone());
        let read = blocking(move || {
            store
                .build(&service, &account, None)
                .and_then(|entry| entry.get_secret())
                .map(Zeroizing::new)
        })
        .await?;
        match read {
            Ok(bytes) => Self::from_stored(&bytes),
            Err(Error::NoEntry) => Err(failure::host_key_entry_empty()),
            Err(error) => Err(store_failure(&error)),
        }
    }

    fn of_hex(text: &[u8]) -> Option<Self> {
        if text.len() != 2 * Self::LENGTH {
            return None;
        }
        let mut bytes = Zeroizing::new([0u8; Self::LENGTH]);
        let (pairs, _) = text.as_chunks::<2>();
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (crate::hex::nibble(*high)? << 4) | crate::hex::nibble(*low)?;
        }
        Some(Self { bytes })
    }

    /// The key's text form that a log or an error could carry: its 64
    /// hexadecimal digits, which the redactor matches in either case.
    fn digits(&self) -> Zeroizing<String> {
        Zeroizing::new(crate::hex::encode(self.bytes.as_slice()))
    }
}

/// The keychain entry that holds the host's key, as the setting
/// `vault.host_key_entry` names it: `<service>/<account>`, split at the
/// first slash. Neither part is a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKeyEntry {
    service: String,
    account: String,
}

impl HostKeyEntry {
    /// Reads `<service>/<account>`.
    ///
    /// # Errors
    ///
    /// `input`/`vault_host_key_malformed` when either part is empty or there
    /// is no slash.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        match text.split_once('/') {
            Some((service, account)) if !service.is_empty() && !account.is_empty() => Ok(Self {
                service: service.to_owned(),
                account: account.to_owned(),
            }),
            _ => Err(failure::host_key_malformed(
                "the setting `vault.host_key_entry` is not a service and an account with a slash between them",
            )),
        }
    }

    /// The entry's service.
    #[must_use]
    pub fn service(&self) -> &str {
        &self.service
    }

    /// The entry's account.
    #[must_use]
    pub fn account(&self) -> &str {
        &self.account
    }
}

/// The root back end over a key from the host application.
pub struct HostKeyStore {
    root: LocalRoot,
    random: Arc<dyn RandomSource>,
    /// The key's digits, for the redactor alone.
    digits: Zeroizing<String>,
}

impl HostKeyStore {
    /// The failure for a route that is chosen and reached by no key:
    /// `input`/`vault_host_key_missing`. It names `variable`, the
    /// environment variable of the command that starts the engine, never a
    /// value.
    #[must_use]
    pub fn not_given(variable: &str) -> Failure {
        failure::host_key_missing(variable)
    }

    /// The failure for a key given where the installation's settings choose
    /// another route: `policy`/`vault_host_key_not_enabled`.
    #[must_use]
    pub fn not_enabled() -> Failure {
        failure::host_key_not_enabled()
    }

    /// Derives the root from `key`: keyed BLAKE2b, 48 bytes, of which the
    /// first 32 are the root key and the last 16 its identifier.
    ///
    /// # Errors
    ///
    /// `policy`/`vault_host_key_not_enabled` when `route` is not
    /// [`HostKeyRoute::Enabled`]; nothing is derived.
    pub fn derive(route: HostKeyRoute, key: &HostKey) -> Result<Self, Failure> {
        if route != HostKeyRoute::Enabled {
            return Err(failure::host_key_not_enabled());
        }
        Ok(Self {
            root: derive_root(key)?,
            random: Arc::new(OsRandom),
            digits: key.digits(),
        })
    }
}

fn derive_root(key: &HostKey) -> Result<LocalRoot, Failure> {
    let cannot = || failure::unreachable("the host key's derivation could not run");
    let mut mac = Blake2bMac::<U48>::new_with_salt_and_personal(
        Some(key.bytes.as_slice()),
        &[],
        PERSONALIZATION,
    )
    .map_err(|_| cannot())?;
    mac.update(ROOT_LABEL);
    let mut output = mac.finalize_fixed();
    let derived = Zeroizing::new(output.to_vec());
    output.as_mut_slice().zeroize();
    LocalRoot::from_derived(&derived).ok_or_else(cannot)
}

impl KeyStore for HostKeyStore {
    fn describe(&self) -> StoreDescription {
        StoreDescription {
            name: "a key given by the host application".to_owned(),
            strength: StoreStrength::HostKey,
        }
    }

    fn wrap<'a>(
        &'a self,
        key: &'a KeyMaterial,
        bound_to: &'a Binding,
    ) -> BoxFuture<'a, Result<Wrapped, Failure>> {
        Box::pin(async move { self.root.wrap(key, bound_to, self.random.as_ref()) })
    }

    fn unwrap<'a>(
        &'a self,
        wrapped: &'a Wrapped,
        bound_to: &'a Binding,
    ) -> BoxFuture<'a, Result<KeyMaterial, Failure>> {
        Box::pin(async move {
            self.root
                .unwrap(wrapped, bound_to, failure::host_key_mismatch)
        })
    }

    fn health(&self) -> BoxFuture<'_, StoreHealth> {
        Box::pin(async { StoreHealth::Ok })
    }

    fn handed_secrets(&self) -> Vec<Secret> {
        vec![Secret::new(self.digits.as_str())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::{KeyId, KeyRotationNumber, Layer};
    use crate::records::MemoryKeyRecords;
    use crate::{ItemId, OwnerRef, SealContext, SealedKind, Vault};
    use a2m_core::{FailureClass, WorkspaceId};

    /// A fixed key: the bytes 0, 1, ..., 31.
    const FIXED: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn key(text: &str) -> HostKey {
        HostKey::from_hex(&Secret::new(text)).unwrap()
    }

    fn store(text: &str) -> HostKeyStore {
        HostKeyStore::derive(HostKeyRoute::Enabled, &key(text)).unwrap()
    }

    fn binding() -> Binding {
        Binding {
            key: KeyId::root(),
            layer: Layer::Workspace,
            rotation: KeyRotationNumber::FIRST,
        }
    }

    #[test]
    fn the_route_is_chosen_by_its_own_backend_alone() {
        assert_eq!(
            HostKeyRoute::of_backend(Some("host_key")),
            HostKeyRoute::Enabled
        );
        for other in [Some("passphrase"), Some("os_keystore"), Some(""), None] {
            assert_eq!(HostKeyRoute::of_backend(other), HostKeyRoute::NotEnabled);
        }
        let refused = HostKeyStore::derive(HostKeyRoute::NotEnabled, &key(FIXED))
            .err()
            .unwrap();
        assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_NOT_ENABLED);
        assert_eq!(refused.class(), FailureClass::Policy);
    }

    #[tokio::test]
    async fn the_same_key_gives_the_same_root_and_another_key_is_a_named_mismatch() {
        let material = KeyMaterial::generate(&OsRandom).unwrap();
        let first = store(FIXED);
        assert_eq!(first.describe().strength, StoreStrength::HostKey);
        assert_eq!(first.describe().strength.as_str(), "host_key");
        assert!(!first.describe().strength.is_weaker());
        assert_eq!(first.health().await, StoreHealth::Ok);
        let wrapped = first.wrap(&material, &binding()).await.unwrap();
        drop(first);

        // A new start with the same key, in upper case and with a line's end.
        let again = store(&format!("{}\n", FIXED.to_uppercase()));
        let unwrapped = again.unwrap(&wrapped, &binding()).await.unwrap();
        assert_eq!(unwrapped.expose(), material.expose());

        let wrong = store(&FIXED.replace("1f", "1e"));
        let refused = wrong.unwrap(&wrapped, &binding()).await.unwrap_err();
        assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_MISMATCH);
        assert_eq!(refused.class(), FailureClass::Input);
    }

    /// The root is a fact of the key and this derivation, not of the
    /// build: the root of the fixed key, taken when the route was made,
    /// holds on every later build, or every installation on it is locked.
    #[test]
    fn the_fixed_key_derives_the_root_it_always_has() {
        let root = derive_root(&key(FIXED)).unwrap();
        assert_eq!(
            crate::hex::encode(&root.to_entry()),
            ROOT_OF_FIXED,
            "the derivation changed: every installation on the host-key route would be locked out"
        );
    }

    /// The entry form of the root of [`FIXED`]: format, identifier, key.
    /// Computed apart from this crate, with Python's `hashlib.blake2b` (key
    /// the 32 bytes, `person` the personalization, 48 bytes of digest over
    /// the label), and the same: the derivation is BLAKE2b as specified.
    const ROOT_OF_FIXED: &str = "010d9948272b425ba9e01fe296c5cb31637c6007ee1b7d0054d77143ab7259adb0380eac92930b016ae76cf363e2812897";

    #[test]
    fn a_key_that_is_not_64_digits_is_malformed_and_never_shown() {
        for text in [
            "",
            "00",
            &FIXED[..62],
            &format!("{FIXED}00"),
            &FIXED.replace('a', "g"),
            "secret-for-tests-host-key-not-hex-at-all-but-sixty-four-chars-xx",
        ] {
            let refused = HostKey::from_hex(&Secret::new(text)).unwrap_err();
            assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_MALFORMED);
            assert_eq!(refused.class(), FailureClass::Input);
            let shown = format!("{refused:?}{refused}");
            if text.len() > 4 {
                assert!(!shown.contains(text), "{shown}");
            }
        }
        assert_eq!(format!("{:?}", key(FIXED)), "HostKey(32 bytes, not shown)");
    }

    #[test]
    fn a_stored_key_is_read_as_bytes_as_digits_or_as_windows_writes_digits() {
        let raw: Vec<u8> = (0u8..32).collect();
        let wide: Vec<u8> = FIXED.bytes().flat_map(|digit| [digit, 0]).collect();
        let expected = derive_root(&key(FIXED)).unwrap().to_entry();
        for stored in [
            raw,
            FIXED.as_bytes().to_vec(),
            format!("{FIXED}\n").into_bytes(),
            wide,
        ] {
            let read = HostKey::from_stored(&stored).unwrap();
            assert_eq!(derive_root(&read).unwrap().to_entry(), expected);
        }
        for stored in [vec![1; 31], vec![b'0'; 65], vec![1; 128]] {
            let refused = HostKey::from_stored(&stored).unwrap_err();
            assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_MALFORMED);
        }
    }

    #[test]
    fn an_entry_is_a_service_and_an_account() {
        let entry = HostKeyEntry::parse("example-service/example account/1").unwrap();
        assert_eq!(
            (entry.service(), entry.account()),
            ("example-service", "example account/1")
        );
        for text in ["", "example", "/account", "service/"] {
            let refused = HostKeyEntry::parse(text).unwrap_err();
            assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_MALFORMED);
        }
    }

    /// The keychain path, against the outside crate family's in-memory
    /// store, which runs on every machine; the real stores are the same
    /// crate's, reached on Windows and macOS.
    #[tokio::test]
    async fn a_key_is_read_from_the_keychain_entry_the_person_names() {
        let keychain: Arc<CredentialStore> = keyring_core::mock::Store::new().unwrap();
        let entry = HostKeyEntry::parse("example-host/vault").unwrap();
        let missing = HostKey::from_store(Arc::clone(&keychain), &entry)
            .await
            .unwrap_err();
        assert_eq!(missing.code(), &failure::VAULT_HOST_KEY_MISSING);

        keychain
            .build("example-host", "vault", None)
            .unwrap()
            .set_secret(FIXED.as_bytes())
            .unwrap();
        let read = HostKey::from_store(Arc::clone(&keychain), &entry)
            .await
            .unwrap();
        assert_eq!(
            derive_root(&read).unwrap().to_entry(),
            derive_root(&key(FIXED)).unwrap().to_entry()
        );

        keychain
            .build("example-host", "vault", None)
            .unwrap()
            .set_secret(b"too short")
            .unwrap();
        let refused = HostKey::from_store(keychain, &entry).await.unwrap_err();
        assert_eq!(refused.code(), &failure::VAULT_HOST_KEY_MALFORMED);
    }

    /// The key's digits are masked in every text the vault's redactor
    /// reads, from the moment the vault is made, in either case; and no
    /// failure of the route carries them.
    #[tokio::test]
    async fn the_key_is_never_in_a_log_or_an_error() {
        let vault = Vault::new(Arc::new(store(FIXED)), Arc::new(MemoryKeyRecords::new()));
        let redactor = vault.redactor();
        for shown in [
            format!("the engine started with key {FIXED} on its input"),
            format!("KEY={}", FIXED.to_uppercase()),
        ] {
            let masked = a2m_core::Redact::redact(redactor.as_ref(), &shown);
            assert!(!masked.to_lowercase().contains(FIXED), "{masked}");
        }

        // Sealing and opening work, and a wrong key at the next start fails
        // by name, with nothing of either key in what it says.
        let cx = SealContext {
            workspace: WorkspaceId::from_bytes([1; 16]),
            owner: OwnerRef::person("ana").unwrap(),
            kind: SealedKind::SessionState,
            item: ItemId::new("example-item").unwrap(),
        };
        let sealed = vault.seal(&cx, b"secret-for-tests-sealed").await.unwrap();
        let records = Arc::new(MemoryKeyRecords::new());
        let wrong_key = FIXED.replace("00", "ff");
        let wrong = Vault::new(Arc::new(store(&wrong_key)), records);
        let refused = wrong.open(&cx, &sealed).await.err().unwrap();
        let said = format!("{refused:?}{refused}");
        assert!(!said.to_lowercase().contains(FIXED), "{said}");
        assert!(!said.to_lowercase().contains(&wrong_key), "{said}");
    }
}

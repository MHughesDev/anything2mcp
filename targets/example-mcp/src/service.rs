//! The stand as a local service named by its discovery file: a key it
//! proves it holds, the answer to a challenge, and the file it writes
//! (decision 0534). Written here from the format's description, not from
//! the product's code, so that the two share no mistake.
//!
//! The file is a JSON object: `version` 1, `url` the MCP endpoint's
//! address, and `service_identity`, `ed25519:` and the public key's 64
//! lower-case hexadecimal digits. A challenge is `GET` at [`PROOF_PATH`]
//! with `challenge` in the query, 64 hexadecimal digits; the answer is
//! `{"signature": ...}`, the 128 hexadecimal digits of the Ed25519
//! signature over [`PROOF_CONTEXT`], the origin the stand was reached at,
//! and the challenge, one to a line.

use std::fmt;
use std::path::Path;

use ring::signature::{Ed25519KeyPair, KeyPair};

/// The path a challenge is asked at.
pub const PROOF_PATH: &str = "/.well-known/anything2mcp-proof";
/// The first line of what is signed.
pub const PROOF_CONTEXT: &str = "anything2mcp-proof:1";

/// A service's Ed25519 key pair, made from a seed so that a test can make
/// the same key twice.
pub struct ServiceKey {
    pair: Ed25519KeyPair,
}

impl fmt::Debug for ServiceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceKey")
            .field("pin", &self.pin())
            .finish()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl ServiceKey {
    /// The key pair whose secret is `seed`.
    ///
    /// # Panics
    ///
    /// Never: every 32 bytes are a seed.
    #[must_use]
    pub fn from_seed(seed: [u8; 32]) -> Self {
        #[allow(clippy::expect_used, reason = "every 32 bytes are an Ed25519 seed")]
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).expect("32 bytes are a seed");
        Self { pair }
    }

    /// The public key as a target pins it and the discovery file names it:
    /// `ed25519:` and 64 lower-case hexadecimal digits.
    #[must_use]
    pub fn pin(&self) -> String {
        format!("ed25519:{}", hex(self.pair.public_key().as_ref()))
    }

    /// The signature over a challenge, as hexadecimal digits.
    pub(crate) fn sign(&self, origin: &str, challenge: &str) -> String {
        let message = format!("{PROOF_CONTEXT}\n{origin}\n{challenge}");
        hex(self.pair.sign(message.as_bytes()).as_ref())
    }
}

/// How a stand answers a challenge: with its key, over the origin it was
/// reached at, or over another origin, as a program that relays the
/// challenge to the real service and passes its answer on would.
#[derive(Debug)]
pub(crate) struct Proving {
    pub(crate) key: ServiceKey,
    pub(crate) origin: Option<String>,
}

/// The text of a discovery file that names `url` and `key`.
#[must_use]
pub fn discovery_text(url: &str, key: &ServiceKey) -> String {
    serde_json::json!({"version": 1, "url": url, "service_identity": key.pin()}).to_string()
}

/// Writes the discovery file at `path`, as a service does when it starts.
///
/// # Errors
///
/// Returns the error of the write.
pub fn write_discovery(path: &Path, url: &str, key: &ServiceKey) -> std::io::Result<()> {
    std::fs::write(path, discovery_text(url, key))
}

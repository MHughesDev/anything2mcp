//! A local service named by its discovery file (decision 0534).
//!
//! A local MCP service whose port can change is named in a target by the
//! file it writes, never by its port: the surface's address is
//! `discovery:` and the file's absolute path, and the surface pins the
//! service's Ed25519 public key under `service_identity`. Neither changes when
//! the port does, so the compiled target and its digest do not either.
//!
//! At every prepare the driver reads the file, takes the address it names
//! only if it is plain `http` on a loopback address written as an IP
//! address, with a port, and asks the program there to sign a fresh
//! challenge with the pinned key, over the address it was reached at. Only
//! then is an MCP request sent. The file is a hint and is never trusted:
//! whoever could change it can send the engine to a loopback port and no
//! further, and only the pinned key's holder answers there.

use a2m_core::{Failure, FailureClass, ScopedHost};
use a2m_provider::{Deadline, StepFailure};
use serde::Deserialize;

use crate::codes::{self, unsent};

/// What starts the address of a surface named by its discovery file.
pub(crate) const DISCOVERY_PREFIX: &str = "discovery:";
/// The surface field that pins the service's key.
pub(crate) const SERVICE_KEY: &str = "service_identity";
/// What starts a key's text: the algorithm, then 64 hexadecimal digits.
const KEY_PREFIX: &str = "ed25519:";
/// The path, at the service's own origin, that answers a challenge.
pub(crate) const PROOF_PATH: &str = "/.well-known/anything2mcp-proof";
/// The first line of what the service signs.
pub(crate) const PROOF_CONTEXT: &str = "anything2mcp-proof:1";
/// The one version of the discovery file's format.
pub(crate) const DISCOVERY_VERSION: u64 = 1;
/// The longest discovery file that is read.
const MAX_FILE_BYTES: u64 = 4 * 1024;
/// The longest answer to a challenge that is read.
const MAX_PROOF_BYTES: usize = 1024;

/// The path of the discovery file an address names, when it names one.
pub(crate) fn discovery_path(address: &str) -> Option<&str> {
    address.strip_prefix(DISCOVERY_PREFIX)
}

/// Whether `path` may name a discovery file: absolute on some system the
/// product runs on, naming its file directly, and not on another machine's
/// share. The same on every machine, so the compiler and the driver agree.
pub(crate) fn path_is_usable(path: &str) -> bool {
    use a2m_core::DeclaredProgram as Paths;
    Paths::is_absolute_path(path) && Paths::is_direct_path(path) && !Paths::is_share_path(path)
}

/// A service's Ed25519 public key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ServiceKey([u8; 32]);

impl ServiceKey {
    /// Reads `ed25519:` and 64 lower-case hexadecimal digits.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let bytes = hex(text.strip_prefix(KEY_PREFIX)?)?;
        Some(Self(bytes.try_into().ok()?))
    }
}

/// Lower-case hexadecimal digits as bytes; `None` for anything else.
fn hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    text.as_bytes()
        .chunks(2)
        .map(|pair| Some(digit(pair[0])? << 4 | digit(pair[1])?))
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The discovery file, as the service writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoveryFile {
    version: u64,
    url: String,
    service_identity: String,
}

/// The answer to a challenge.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    signature: String,
}

/// What a service signs: the context, the origin it was reached at, and
/// the challenge, one to a line.
#[must_use]
pub(crate) fn proof_message(origin: &str, challenge: &str) -> String {
    format!("{PROOF_CONTEXT}\n{origin}\n{challenge}")
}

fn failure(
    class: FailureClass,
    code: &a2m_core::FailureCode,
    message: impl Into<String>,
    next: &str,
) -> StepFailure {
    unsent(Failure::new(class, code.clone(), message, next))
}

fn not_running(what: &str) -> StepFailure {
    failure(
        FailureClass::Busy,
        &codes::SERVICE_NOT_RUNNING,
        format!("The local service the surface names is not running: {what}. Nothing was sent."),
        "Start the local service, which writes its discovery file as it starts, then try again.",
    )
}

fn unreadable(what: &str) -> StepFailure {
    failure(
        FailureClass::UnknownVariant,
        &codes::DISCOVERY_FILE_UNREADABLE,
        format!("The local service's discovery file cannot be used: {what}. Nothing was sent."),
        "Check that the service writes its discovery file in the format of spec section 304: a JSON object of `version` 1, `url`, and `service_identity`, at most 4 KiB.",
    )
}

fn not_proven(what: &str) -> StepFailure {
    failure(
        FailureClass::Policy,
        &codes::SERVICE_NOT_PROVEN,
        format!(
            "The program at the address the discovery file names did not prove it is the service the published target pins: {what}. No MCP request was sent to it."
        ),
        "Stop whatever program holds that address and start the local service again, so that it writes its discovery file afresh. A service whose key changed is pinned again by a publish.",
    )
}

/// Reads the discovery file at `path` and gives the address it names,
/// once the program there has proven it holds `pinned`.
pub(crate) async fn resolve(
    path: &str,
    pinned: &ServiceKey,
    deadline: Deadline,
) -> Result<String, StepFailure> {
    let file = read(path, deadline).await?;
    if file.version != DISCOVERY_VERSION {
        return Err(unreadable("it is of another version of the format"));
    }
    let origin = loopback_origin(&file.url)?;
    let Some(named) = ServiceKey::parse(&file.service_identity) else {
        return Err(unreadable(
            "its `service_identity` is not `ed25519:` and 64 hexadecimal digits",
        ));
    };
    if &named != pinned {
        return Err(failure(
            FailureClass::Drift,
            &codes::SERVICE_KEY_CHANGED,
            "The local service's discovery file names another key than the one the published target pins: the service's key changed, or another program wrote the file. Nothing was sent.",
            "If the service was set up again and its new key is the one to trust, write it under the surface's `service_identity` and publish; otherwise stop the program that wrote the file.",
        ));
    }
    prove(&origin, pinned, deadline).await?;
    Ok(file.url)
}

/// Reads the file whole, up to its limit, off the async threads.
async fn read(path: &str, deadline: Deadline) -> Result<DiscoveryFile, StepFailure> {
    use std::io::Read;

    let owned = path.to_owned();
    let reading = tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(owned)?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    });
    let bytes = match tokio::time::timeout_at(deadline.at(), reading).await {
        Err(_) => {
            return Err(unsent(codes::timeout("while its discovery file was read")));
        }
        Ok(Err(_)) => return Err(unreadable("it could not be read")),
        Ok(Ok(Err(error))) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(not_running("its discovery file is not there"));
        }
        Ok(Ok(Err(_))) => return Err(unreadable("it could not be read")),
        Ok(Ok(Ok(bytes))) => bytes,
    };
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_FILE_BYTES {
        return Err(unreadable("it is longer than 4 KiB"));
    }
    serde_json::from_slice(&bytes).map_err(|_| {
        unreadable("it is not a JSON object of `version`, `url`, and `service_identity` alone")
    })
}

/// The origin of `url`, `http://`, a loopback IP address as the URL parser
/// writes it, `:`, and the port, which is 80 when the address names none;
/// a named stop for any other.
fn loopback_origin(url: &str) -> Result<String, StepFailure> {
    let refused = || {
        failure(
            FailureClass::Policy,
            &codes::SERVICE_ADDRESS_NOT_LOOPBACK,
            "The local service's discovery file names an address that is not plain `http` to `127.0.0.1` or `[::1]`, with no user part, query, or fragment. Nothing was sent.",
            "Make the service listen on 127.0.0.1 or ::1 and write that address, with its port, under `url` in its discovery file.",
        )
    };
    let parsed = reqwest::Url::parse(url).map_err(|_| refused())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "http"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || ScopedHost::of_host(host).may_leave_this_machine()
        // The two the review states, so what a reviewer read is all it
        // reaches; another address of 127.0.0.0/8 is refused as well.
        || !matches!(host, "127.0.0.1" | "[::1]")
    {
        return Err(refused());
    }
    // The parser drops port 80 from an `http` address, so the origin
    // always states the port, whether or not the file wrote it.
    let Some(port) = parsed.port_or_known_default() else {
        return Err(refused());
    };
    Ok(format!("http://{host}:{port}"))
}

/// Asks the program at `origin` to sign a fresh challenge, and checks the
/// signature with the pinned key. The request carries the challenge alone:
/// no credential, and nothing of the run.
async fn prove(origin: &str, pinned: &ServiceKey, deadline: Deadline) -> Result<(), StepFailure> {
    use ring::rand::SecureRandom;

    let mut challenge = [0u8; 32];
    ring::rand::SystemRandom::new()
        .fill(&mut challenge)
        .map_err(|_| {
            unsent(codes::unavailable(
                "No challenge could be made: the system gave no random bytes.",
            ))
        })?;
    let challenge = to_hex(&challenge);
    let trust = a2m_auth::tls::installed().map_err(unsent)?;
    let client = a2m_auth::tls::client_builder(&trust)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| {
            unsent(codes::unavailable(
                "The HTTP client for the local service could not be made.",
            ))
        })?;
    let asking = async {
        let mut response = client
            .get(format!("{origin}{PROOF_PATH}?challenge={challenge}"))
            .send()
            .await?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > MAX_PROOF_BYTES {
                return Ok((status, None));
            }
            body.extend_from_slice(&chunk);
        }
        Ok::<_, reqwest::Error>((status, Some(body)))
    };
    let (status, body) = match tokio::time::timeout_at(deadline.at(), asking).await {
        Err(_) => {
            return Err(unsent(codes::timeout(
                "the challenge to prove it is the service the target pins",
            )));
        }
        Ok(Err(error)) if error.is_connect() => {
            return Err(not_running(
                "nothing answers at the address its discovery file names",
            ));
        }
        Ok(Err(_)) => return Err(not_proven("its answer to the challenge broke off")),
        Ok(Ok(answer)) => answer,
    };
    if status != 200 {
        return Err(not_proven("it does not answer the challenge"));
    }
    let signature = body
        .and_then(|body| serde_json::from_slice::<Proof>(&body).ok())
        .and_then(|proof| hex(&proof.signature))
        .ok_or_else(|| not_proven("its answer to the challenge is not a signature"))?;
    let message = proof_message(origin, &challenge);
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &pinned.0)
        .verify(message.as_bytes(), &signature)
        .map_err(|_| not_proven("its signature is not made with the pinned key"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    #[test]
    fn a_key_is_its_algorithm_and_64_lower_case_hexadecimal_digits() {
        let text = format!("ed25519:{}", "0a".repeat(32));
        assert_eq!(ServiceKey::parse(&text), Some(ServiceKey([10; 32])));
        for wrong in [
            "0a".repeat(32),
            format!("ed25519:{}", "0A".repeat(32)),
            format!("ed25519:{}", "0a".repeat(31)),
            format!("ed25519:{}0", "0a".repeat(32)),
            format!("rsa:{}", "0a".repeat(32)),
        ] {
            assert_eq!(ServiceKey::parse(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn only_plain_http_to_a_loopback_ip_with_a_port_is_taken() {
        assert_eq!(
            loopback_origin("http://127.0.0.1:43117/mcp").unwrap(),
            "http://127.0.0.1:43117"
        );
        assert_eq!(
            loopback_origin("http://[::1]:43117/mcp").unwrap(),
            "http://[::1]:43117"
        );
        // The parser drops the default port; the origin states it.
        assert_eq!(
            loopback_origin("http://127.0.0.1/mcp").unwrap(),
            "http://127.0.0.1:80"
        );
        assert_eq!(
            loopback_origin("http://127.0.0.1:80/mcp").unwrap(),
            "http://127.0.0.1:80"
        );
        for refused in [
            "http://localhost:43117/mcp",
            "http://192.0.2.10:43117/mcp",
            "https://127.0.0.1:43117/mcp",
            "http://user@127.0.0.1:43117/mcp",
            "http://127.0.0.1:43117/mcp?x=1",
            "http://127.0.0.1:43117/mcp#part",
            "http://[::ffff:127.0.0.1]:43117/mcp",
            "http://127.0.0.2:43117/mcp",
            "not an address",
        ] {
            let failure = loopback_origin(refused).unwrap_err();
            assert_eq!(
                failure.failure.code(),
                &codes::SERVICE_ADDRESS_NOT_LOOPBACK,
                "{refused}"
            );
        }
    }

    #[test]
    fn a_discovery_path_is_absolute_direct_and_local() {
        assert!(path_is_usable(
            "/home/someone/.local/state/service/mcp.json"
        ));
        assert!(path_is_usable("C:\\Users\\someone\\service\\mcp.json"));
        for refused in [
            "mcp.json",
            "/home/someone/../other/mcp.json",
            "\\\\server\\share\\mcp.json",
        ] {
            assert!(!path_is_usable(refused), "{refused}");
        }
    }
}

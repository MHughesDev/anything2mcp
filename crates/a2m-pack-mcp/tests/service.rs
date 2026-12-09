//! A local service named by its discovery file, against the HTTP form of
//! the test stand started as such a service (decision 0534). The compiled
//! target names the file and pins the service's key; it names no port. The
//! stand says what it received, so a refusal is proven by what never
//! reached it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

mod common;

use std::path::{Path, PathBuf};

use a2m_core::{CompiledTarget, FailureClass, Value, Values};
use a2m_pack_mcp::codes;
use a2m_provider::{Authority, Observed, Posture, Registry, Sent, StepFailure, StepOutcome};
use common::{
    Folder, compile, fence_of, input, key, prepare, record, registry, running, shown, steps, store,
    surface, token, write_target,
};
use example_mcp::harness::HttpStand;
use example_mcp::service::{ServiceKey, discovery_text, write_discovery};

/// The fixture's address of the `orders` surface, which a target named by
/// a discovery file replaces.
const FIXTURE_ADDRESS: &str = "    address: \"http://127.0.0.1:9/mcp\"\n";

fn the_key() -> ServiceKey {
    ServiceKey::from_seed([7; 32])
}

fn another_key() -> ServiceKey {
    ServiceKey::from_seed([9; 32])
}

/// The fixture target with the `orders` surface's address and key lines
/// replaced by `lines`, compiled.
fn compiled_with(registry: &Registry, folder: &Folder, lines: &str) -> CompiledTarget {
    let root = folder.path().join("target");
    write_target(&root, &|path, text| {
        if path == "target.yaml" {
            assert!(text.contains(FIXTURE_ADDRESS));
            text.replace(FIXTURE_ADDRESS, lines)
        } else {
            text
        }
    });
    match compile(registry, &root) {
        Ok(compiled) => compiled.compiled_target,
        Err(problems) => panic!("the target does not compile:\n{}", shown(&problems)),
    }
}

/// The surface lines that name the discovery file at `file` and pin `key`.
/// Single quotes keep a Windows path's backslashes as they are.
fn named_by(file: &Path, key: &ServiceKey) -> String {
    format!(
        "    address: 'discovery:{}'\n    service_identity: \"{}\"\n",
        file.display(),
        key.pin()
    )
}

struct Scene {
    folder: Folder,
    registry: Registry,
    compiled_target: CompiledTarget,
    file: PathBuf,
}

impl Scene {
    /// A target that names the discovery file in its own folder and pins
    /// [`the_key`]. Nothing is written to the file.
    fn new() -> Self {
        let folder = Folder::new("service");
        let registry = registry(&folder);
        let file = folder.path().join("service.json");
        let compiled_target = compiled_with(&registry, &folder, &named_by(&file, &the_key()));
        Self {
            folder,
            registry,
            compiled_target,
            file,
        }
    }

    /// Writes the discovery file as a service at `url` holding `key` does.
    fn discovered(&self, url: &str, key: &ServiceKey) {
        write_discovery(&self.file, url, key).unwrap();
    }

    async fn get(&self, order: &str) -> Result<StepOutcome, StepFailure> {
        let surface = surface(&self.compiled_target, "orders", None);
        let (handle, mut prepared) = prepare(
            &self.registry,
            &self.compiled_target,
            &surface,
            fence_of(7),
            Posture::Live,
            None,
        )
        .await?;
        let step = steps(&self.compiled_target, "example_order_get").act;
        let args = Values::new().with("order_id", order);
        let result = handle
            .act(
                &mut prepared,
                &step,
                &input(&args, None, None, None),
                Authority::Read,
            )
            .await;
        handle.release(prepared, result.is_err()).await;
        result
    }
}

fn done(outcome: Result<StepOutcome, StepFailure>) -> Observed {
    match outcome {
        Ok(StepOutcome::Done(observed)) => observed,
        other => panic!("the step was not done: {other:?}"),
    }
}

fn failed(outcome: Result<StepOutcome, StepFailure>) -> (FailureClass, String, Sent) {
    let failure = outcome.expect_err("the step must fail");
    (
        failure.failure.class(),
        failure.failure.code().as_str().to_owned(),
        failure.sent,
    )
}

fn code(class: FailureClass, code: &a2m_core::FailureCode) -> (FailureClass, String, Sent) {
    (class, code.as_str().to_owned(), Sent::NotSent)
}

/// Nothing of the protocol reached the stand: no handshake, no call.
fn untouched(stand: &HttpStand) {
    let control = stand.control();
    assert_eq!(control.request_count("initialize").unwrap(), 0);
    assert!(control.calls().unwrap().is_empty());
}

#[tokio::test]
async fn the_port_moves_and_the_same_compiled_target_reaches_the_service_with_no_new_publish() {
    let scene = Scene::new();
    let first = HttpStand::start_service(the_key()).await.unwrap();
    scene.discovered(&first.url(), &the_key());
    // The compiled target names the file and the key, never the port.
    let port = first.base().rsplit(':').next().unwrap().to_owned();
    let orders = surface(&scene.compiled_target, "orders", None).surface;
    assert!(orders.address.starts_with("discovery:"));
    assert!(!orders.address.contains(&port));

    let read = done(scene.get("A-100").await);
    assert_eq!(read.values.get("status"), Some(&Value::from("draft")));
    assert_eq!(first.control().calls_to("orders_get").unwrap(), 1);
    assert_eq!(first.control().proofs().unwrap(), 1);

    // The service starts again on another port and writes its file afresh.
    // The same target, compiled again from the same files, is the same.
    let second = HttpStand::start_service(the_key()).await.unwrap();
    assert_ne!(second.base(), first.base());
    scene.discovered(&second.url(), &the_key());
    drop(first);
    let again = compiled_with(
        &scene.registry,
        &scene.folder,
        &named_by(&scene.file, &the_key()),
    );
    assert_eq!(again, scene.compiled_target);

    let read = done(scene.get("A-100").await);
    assert_eq!(read.values.get("status"), Some(&Value::from("draft")));
    assert_eq!(second.control().calls_to("orders_get").unwrap(), 1);
    assert_eq!(second.control().proofs().unwrap(), 1);
}

#[tokio::test]
async fn a_write_through_a_discovered_service_is_sent_once_and_read_back_from_the_stand() {
    let scene = Scene::new();
    let stand = HttpStand::start_service(the_key()).await.unwrap();
    scene.discovered(&stand.url(), &the_key());
    let control = stand.control();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let surface = surface(&scene.compiled_target, "orders", None);
    let (handle, mut prepared) = prepare(
        &scene.registry,
        &scene.compiled_target,
        &surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let update = steps(&scene.compiled_target, "example_order_note_update");
    let args = Values::new()
        .with("order_id", "A-100")
        .with("field", "note")
        .with("value", "Leave at the gate");
    let order = key("A-100");
    let intent = token(&ledger, fence, 0, "A-100").await;
    done(
        handle
            .act(
                &mut prepared,
                &update.act,
                &input(&args, Some(record(&fence, 0)), Some(&order), None),
                Authority::Write(&intent),
            )
            .await,
    );
    assert_eq!(control.write_count("A-100").unwrap(), 1);
    let stored = control.stored_order("A-100").unwrap().unwrap();
    assert_eq!(stored.note, "Leave at the gate");
    let none = Values::new();
    let read = done(
        handle
            .act(
                &mut prepared,
                &update.read_back.unwrap(),
                &input(&none, Some(record(&fence, 0)), Some(&order), None),
                Authority::Read,
            )
            .await,
    );
    assert_eq!(
        read.values.get("note").and_then(Value::as_text),
        Some(stored.note.as_str())
    );
    assert!(handle.release(prepared, false).await.complete);
    assert_eq!(control.proofs().unwrap(), 1);
}

#[tokio::test]
async fn an_impostor_that_signs_with_another_key_gets_no_request() {
    let scene = Scene::new();
    // It copies the pinned key, which is public, into the file; it cannot
    // sign with it.
    let impostor = HttpStand::start_service(another_key()).await.unwrap();
    scene.discovered(&impostor.url(), &the_key());
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Policy, &codes::SERVICE_NOT_PROVEN)
    );
    assert_eq!(impostor.control().proofs().unwrap(), 1);
    untouched(&impostor);
}

#[tokio::test]
async fn an_impostor_that_relays_the_services_signature_over_its_own_origin_gets_no_request() {
    let scene = Scene::new();
    let service = HttpStand::start_service(the_key()).await.unwrap();
    // It holds the real key here, standing for a program that passes each
    // challenge to the real service and returns its answer: the signature
    // is over the service's origin, not the one the engine reached.
    let relay = HttpStand::start_relay(the_key(), service.base())
        .await
        .unwrap();
    scene.discovered(&relay.url(), &the_key());
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Policy, &codes::SERVICE_NOT_PROVEN)
    );
    untouched(&relay);
    untouched(&service);
}

#[tokio::test]
async fn a_program_with_no_answer_to_a_challenge_gets_no_request() {
    let scene = Scene::new();
    let plain = HttpStand::start().await.unwrap();
    scene.discovered(&plain.url(), &the_key());
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Policy, &codes::SERVICE_NOT_PROVEN)
    );
    untouched(&plain);
}

#[tokio::test]
async fn a_file_that_names_another_key_is_drift_and_nothing_is_reached() {
    let scene = Scene::new();
    let other = HttpStand::start_service(another_key()).await.unwrap();
    scene.discovered(&other.url(), &another_key());
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Drift, &codes::SERVICE_KEY_CHANGED)
    );
    assert_eq!(other.control().proofs().unwrap(), 0);
    untouched(&other);
}

#[tokio::test]
async fn a_missing_file_or_a_stopped_service_is_named_as_not_running() {
    let scene = Scene::new();
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Busy, &codes::SERVICE_NOT_RUNNING)
    );
    // The file outlives the service that wrote it.
    let stand = HttpStand::start_service(the_key()).await.unwrap();
    scene.discovered(&stand.url(), &the_key());
    drop(stand);
    assert_eq!(
        failed(scene.get("A-100").await),
        code(FailureClass::Busy, &codes::SERVICE_NOT_RUNNING)
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_as_the_format_is_named_and_nothing_is_reached() {
    let scene = Scene::new();
    let stand = HttpStand::start_service(the_key()).await.unwrap();
    let url = stand.url();
    let pin = the_key().pin();
    let unreadable = [
        "not json".to_owned(),
        "[]".to_owned(),
        serde_json::json!({"version": 2, "url": url, "service_identity": pin}).to_string(),
        serde_json::json!({"version": 1, "url": url}).to_string(),
        serde_json::json!({"version": 1, "url": url, "service_identity": pin, "token": "x"})
            .to_string(),
        serde_json::json!({"version": 1, "url": url, "service_identity": "ed25519:00"}).to_string(),
        format!("{}{}", discovery_text(&url, &the_key()), " ".repeat(5000)),
    ];
    for text in unreadable {
        std::fs::write(&scene.file, &text).unwrap();
        assert_eq!(
            failed(scene.get("A-100").await),
            code(
                FailureClass::UnknownVariant,
                &codes::DISCOVERY_FILE_UNREADABLE
            ),
            "{text}"
        );
    }
    // A folder where the file should be cannot be read either.
    std::fs::remove_file(&scene.file).unwrap();
    std::fs::create_dir(&scene.file).unwrap();
    assert_eq!(
        failed(scene.get("A-100").await),
        code(
            FailureClass::UnknownVariant,
            &codes::DISCOVERY_FILE_UNREADABLE
        )
    );
    assert_eq!(stand.control().proofs().unwrap(), 0);
    untouched(&stand);
}

#[tokio::test]
async fn a_file_that_names_an_address_off_loopback_is_refused_before_it_is_reached() {
    let scene = Scene::new();
    let stand = HttpStand::start_service(the_key()).await.unwrap();
    let port = stand.base().rsplit(':').next().unwrap().to_owned();
    for url in [
        format!("http://localhost:{port}/mcp"),
        "http://192.0.2.10:8080/mcp".to_owned(),
        format!("https://127.0.0.1:{port}/mcp"),
        format!("http://[::ffff:127.0.0.1]:{port}/mcp"),
    ] {
        scene.discovered(&url, &the_key());
        assert_eq!(
            failed(scene.get("A-100").await),
            code(FailureClass::Policy, &codes::SERVICE_ADDRESS_NOT_LOOPBACK),
            "{url}"
        );
    }
    assert_eq!(stand.control().proofs().unwrap(), 0);
    untouched(&stand);
}

#[test]
fn the_compiler_refuses_a_discovery_file_without_a_pinned_key_and_a_key_without_one() {
    let folder = Folder::new("service-lint");
    let registry = registry(&folder);
    let file = folder.path().join("service.json");
    let cases = [
        format!("    address: 'discovery:{}'\n", file.display()),
        "    address: 'discovery:service.json'\n".to_owned(),
        format!(
            "    address: 'discovery:{}'\n    service_identity: \"ed25519:00\"\n",
            file.display()
        ),
        format!(
            "    address: \"http://127.0.0.1:9/mcp\"\n    service_identity: \"{}\"\n",
            the_key().pin()
        ),
    ];
    for lines in cases {
        let root = folder.path().join("target");
        let _ = std::fs::remove_dir_all(&root);
        write_target(&root, &|path, text| {
            if path == "target.yaml" {
                text.replace(FIXTURE_ADDRESS, &lines)
            } else {
                text
            }
        });
        let problems = compile(&registry, &root).expect_err(&lines);
        assert!(
            shown(&problems).contains("mcp.service_unpinned"),
            "{lines}\n{}",
            shown(&problems)
        );
    }
}

#[tokio::test]
async fn an_environment_that_gives_a_pinned_service_a_plain_address_is_refused_unsent() {
    let scene = Scene::new();
    let stand = HttpStand::start_service(the_key()).await.unwrap();
    // As an environment's address for the surface would: the key stays
    // pinned, and nothing would check it at a plain address.
    let moved = surface(&scene.compiled_target, "orders", Some(&stand.url()));
    let failure = prepare(
        &scene.registry,
        &scene.compiled_target,
        &moved,
        fence_of(7),
        Posture::Live,
        None,
    )
    .await
    .map(|_| ())
    .expect_err("the prepare must fail");
    assert_eq!(
        (
            failure.failure.class(),
            failure.failure.code().as_str(),
            failure.sent
        ),
        (
            FailureClass::Policy,
            codes::NOT_GRANTED.as_str(),
            Sent::NotSent
        )
    );
    assert_eq!(stand.control().proofs().unwrap(), 0);
    untouched(&stand);
}

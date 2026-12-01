//! `web_traffic_file`: a saved traffic file a person hands the scout
//! (decision 0525; package RE1).
//!
//! The engine hands it one file of the project's `inputs` folder, checked,
//! under the name [`TRAFFIC_FILE`]; it reads no other, and opens nothing.
//! The file is HAR 1.2, read by the base's [`har_traffic`] by structure
//! alone, and every request kept passes the contract's check,
//! [`kept_by_structure`], with the redactor, as a capture's does. Only
//! requests to the surface's own origin are kept; one to another origin is
//! dropped and counted. What is kept is given as `web_use` gives a capture
//! ([`give_requests`]): `exchange` findings, grouped as a capture groups
//! them, each saying how often and in how many shapes it was seen, and the
//! `endpoint` findings their inference gives. Every finding is `inferred`,
//! of source `third_party`: another program recorded it, and the engine
//! did not see it sent.
//!
//! The other discoverers of this pack read the page; handed a traffic file,
//! they open nothing (see `discover.rs`), so that a scout of a saved file
//! sends nothing to the system.

use std::sync::Arc;

use a2m_core::{Coverage, Failure, FailureClass};
use a2m_pack_web_browser::{HarTraffic, har_traffic};
use a2m_provider::{
    BoxFuture, CapturedTraffic, Discoverer, DiscovererName, DiscoveryReport, DiscoveryScope,
    FindingSink, SandboxPort, SurfaceDescription, kept_by_structure,
};

use crate::codes;
use crate::discover::{Once, Parts, suits_web};
use crate::look::Core;
use crate::watch::{Recorded, exchange, give_requests};

/// The name, among a discovery's checked paths, of a saved traffic file:
/// the name this discoverer's manifest declares under `files`.
pub const TRAFFIC_FILE: &str = "traffic";

/// Whether a discovery was handed a saved traffic file: then it reads the
/// file alone, and no discoverer of this pack opens a page.
pub(crate) fn handed_a_file(scope: &DiscoveryScope<'_>) -> bool {
    scope.paths.get(TRAFFIC_FILE).is_some()
}

fn unreadable(message: &str, next: &str) -> Failure {
    Failure::new(
        FailureClass::Input,
        codes::TRAFFIC_FILE_UNREADABLE,
        message,
        next,
    )
}

/// `web_traffic_file`: what a saved traffic file shows of a web surface.
pub(crate) struct WebTrafficFile(pub(crate) Arc<Parts>, pub(crate) DiscovererName);

impl WebTrafficFile {
    async fn read_file(
        &self,
        scope: &DiscoveryScope<'_>,
        out: &mut dyn FindingSink,
    ) -> Result<DiscoveryReport, Failure> {
        let Some(file) = scope.paths.get(TRAFFIC_FILE) else {
            // Nothing was handed: there is nothing to read.
            return Ok(DiscoveryReport::default());
        };
        let Parts { core, kinds } = &*self.0;
        let (_, start) = Core::start(scope)?;
        let file = file.clone();
        let most = scope.bounds.bytes;
        let bytes = tokio::task::spawn_blocking(move || file.read(most))
            .await
            .map_err(|_| {
                unreadable(
                    "The saved traffic file could not be read.",
                    "Hand the file again; report this if it goes on.",
                )
            })??;
        let read: HarTraffic = har_traffic(&bytes, &start.origin, scope.redact)
            .map_err(|why| {
                unreadable(
                    why.0,
                    "Save the traffic again as HAR 1.2, the format a browser's developer tools save, and hand that file.",
                )
            })?;
        drop(bytes);
        let mut report = DiscoveryReport {
            coverage: Coverage::Partial,
            bounds_hit: Vec::new(),
            dropped: (read.foreign + read.unreadable + read.unanswered + read.past_most) as u64,
        };
        if read.past_most > 0 {
            report.bounds_hit.push("bytes".to_owned());
        }
        let mut requests = Vec::new();
        for one in read.requests {
            // Each request passes the contract's check, with the redactor,
            // one at a time, so that its page stays with it.
            let kept = kept_by_structure(
                CapturedTraffic {
                    requests: vec![one.request],
                    ..CapturedTraffic::default()
                },
                scope.redact,
            );
            report.dropped += kept.withheld as u64;
            for request in kept.requests {
                let (exchange, noted) = exchange(request, one.page.as_deref(), Recorded::File);
                requests.push((exchange, noted, 0));
            }
        }
        let mut out = Once::new(out);
        give_requests(core, kinds, scope, &requests, &mut out, Recorded::File)?;
        Ok(report)
    }
}

impl Discoverer for WebTrafficFile {
    fn name(&self) -> DiscovererName {
        self.1.clone()
    }

    fn suits(&self, surface: &SurfaceDescription) -> bool {
        suits_web(surface)
    }

    fn discover<'a>(
        &'a self,
        _port: &'a dyn SandboxPort,
        scope: &'a DiscoveryScope<'a>,
        out: &'a mut dyn FindingSink,
    ) -> BoxFuture<'a, Result<DiscoveryReport, Failure>> {
        Box::pin(self.read_file(scope, out))
    }
}

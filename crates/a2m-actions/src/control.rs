//! `ControlPort` in one process: everything the engine asks for while it runs a
//! job, answered by the store, the policy engine, the session keeper, and
//! the scheduler directly.
//!
//! One `InProcessControl` is built for one claimed job. It attaches the run
//! and the lease number to every call itself, so the engine can neither
//! forge nor forget them.
//!
//! The engine gives up a call that does not answer in time and drops its
//! future, so every call here stands or falls as one transaction of the
//! store. A transaction that was handed to the store commits or not as a
//! whole, whether or not anyone still waits for it. What follows a commit
//! in a call is only a notice in memory, that a lock may be free or that a
//! run changed, and it is given by a guard as the call ends, however it
//! ends. Two calls keep a blob before they record it, a result and a
//! trace: dropped in between, they leave a blob nothing names, and the call
//! made again stores the same blob under the same name.

use std::sync::Arc;
use std::time::Duration;

use a2m_auth::{AuthEntry, ExpirySign, LeaseRequest, Purpose, SessionKey, SessionLease, Wait};
use a2m_core::{
    CompiledTarget, Coverage, Digest, EffectClass, Failure, FailureClass, Identity, RunState,
    SurfaceIndex, SurfaceName, ToolRuns, Values,
};
use a2m_engine::{
    BoxFuture, Clearance, ControlPort, EngineEvent, Evidence, GuardQuestion, KeptCapture, Preview,
    SessionWant, ShadowCompared, encode_values,
};
use a2m_ledger::{
    Acted, ActedToken, BlobKind, BlobRef, Durability, EventKind, Fence, IntentToken, LockHeld,
    NewBlob, ReadBack, Reconciled, RecordIntent, RecordRef, RetentionClass, RunRow, Settled,
    ShadowComparison,
};
use a2m_logs::Phase;
use a2m_policy::{Context, LimitCheck, ModuleName, Outcome, Question, Resource, ToolRef};
use a2m_sched::{BudgetKey, LeaseRef, RateLimit, ResourceKey};
use a2m_vault::OwnerRef;
use serde_json::json;

use crate::codes;
use crate::kernel::Kernel;
use crate::runner::CallerFacts;

/// How long a job waits for a record another run holds.
const LOCK_WAIT: Duration = Duration::from_secs(60);

/// The keeper's entry for a surface's sign-in, field by field from the
/// compiled target (decision 0121), with what the compiled target says of its
/// surfaces in `environment`: the surfaces the entry covers and every address
/// the target declares, where the sign-in may send (decisions 0245 and 0248).
/// `published` says the compiled target is a published version's: only the
/// caller that knows where the compiled target came from says so, and a
/// drafts' entry is never used to sign in or renew without the person.
/// `session.login` builds the same entry from the same compiled target, so a
/// sign-in a person makes is the session a run leases.
pub(crate) fn entry_of(
    compiled_target: &CompiledTarget,
    auth: &a2m_core::CompiledAuth,
    environment: &a2m_core::Environment,
    published: bool,
) -> AuthEntry {
    let mut entry = AuthEntry::new(auth.provider.clone());
    let surfaces = a2m_auth::EntrySurfaces::of(compiled_target, auth, environment);
    entry.surfaces = if published {
        surfaces.published()
    } else {
        surfaces
    };
    for setting in &auth.settings {
        entry = entry.setting(&setting.name, &setting.value);
    }
    for credential in &auth.credentials {
        entry = entry.credential(&credential.role, credential.reference.clone());
    }
    entry.idle = auth.idle_ms.map(Duration::from_millis);
    entry.absolute = auth.absolute_ms.map(Duration::from_millis);
    entry.attempt_limit = auth.attempt_limit;
    entry.movable = auth.movable;
    entry
}

/// `ControlPort` for one job of one run, in the process that holds the store.
pub(crate) struct InProcessControl {
    kernel: Kernel,
    fence: Fence,
    lease: LeaseRef,
    run: RunRow,
    compiled_target: Arc<CompiledTarget>,
    caller: CallerFacts,
    /// The files a discovery run's stored call hands its discoverers, each
    /// name to its path as the call wrote it (decision 0263). Empty for
    /// every other run.
    discovery_files: std::collections::BTreeMap<String, String>,
    /// What the job leases a session for: a run's own use, or the probe
    /// of a keeper job.
    purpose: Purpose,
}

impl InProcessControl {
    pub(crate) fn new(
        kernel: Kernel,
        fence: Fence,
        lease: LeaseRef,
        run: RunRow,
        compiled_target: Arc<CompiledTarget>,
        caller: CallerFacts,
    ) -> Self {
        Self {
            kernel,
            fence,
            lease,
            run,
            compiled_target,
            caller,
            discovery_files: std::collections::BTreeMap::new(),
            purpose: Purpose::Run,
        }
    }

    /// The same control, leasing sessions for `purpose`.
    pub(crate) fn with_purpose(mut self, purpose: Purpose) -> Self {
        self.purpose = purpose;
        self
    }

    /// The same control, handing a discovery job the files its run's
    /// stored call names.
    pub(crate) fn with_discovery_files(
        mut self,
        files: std::collections::BTreeMap<String, String>,
    ) -> Self {
        self.discovery_files = files;
        self
    }

    fn redacted(&self, failure: Failure) -> Failure {
        self.kernel.redact().redact_failure(&failure)
    }

    /// How hard the commits that only record the run itself, its state, its
    /// result, its evidence, and the decision about it, are pushed to disk.
    /// A run of a tool that only reads has no records and no intents, and
    /// the ledger keeps it without a disk sync on every commit (spec section
    /// 208, Reads): each commit survives a crash of the process, and reaches
    /// the disk with the next synced commit or checkpoint, which the
    /// write-ahead log keeps in order, so nothing later is on disk without
    /// it. Every commit of any other run is synced.
    fn run_durability(&self) -> Durability {
        if self.run.effect == EffectClass::Read {
            Durability::Relaxed
        } else {
            Durability::Synced
        }
    }

    /// Whether the run's compiled target is a draft: a compiled target a
    /// trial or a discovery runs from the drafts is kept in memory as a
    /// draft; every other compiled target a run holds is a published
    /// version's (decision 0248).
    fn drafted(&self) -> bool {
        self.kernel
            .inner
            .drafts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|((target, hash), _, _)| {
                *target == self.run.target && *hash == self.run.target_version
            })
    }

    /// The identity the run acts as: the person who started it. A dedicated
    /// account comes with toolsets, which are not built.
    fn identity(&self) -> Identity {
        Identity::Person(self.run.principal)
    }

    fn surface_index(&self, name: &SurfaceName) -> Option<SurfaceIndex> {
        self.compiled_target
            .surfaces
            .iter()
            .position(|surface| &surface.name == name)
            .and_then(|at| u32::try_from(at).ok())
            .map(SurfaceIndex::new)
    }

    /// The key of the lock on one record, as the scheduler queues waits
    /// for it.
    async fn lock_key(&self, record: RecordRef) -> Result<ResourceKey, Failure> {
        let row = self
            .kernel
            .store()?
            .read(move |tx| tx.ledger().record(record))
            .await?;
        Ok(ResourceKey::record(
            self.run.workspace,
            &self.run.target,
            &self.run.environment,
            &row.key_hash,
        ))
    }

    /// A guard that, when it is dropped, tells the scheduler that the
    /// record's lock may be free, so that the run that waited first asks
    /// the ledger again, and tells whoever follows a run that one changed.
    /// The key is read before the write the guard is made for, so that the
    /// notice needs no further wait and is given even when the call's
    /// future is dropped while its transaction commits. A notice for a
    /// lock that was not released costs a waiter one more look.
    async fn notice(&self, record: RecordRef) -> Notice {
        Notice {
            kernel: self.kernel.clone(),
            key: self.lock_key(record).await.ok(),
        }
    }
}

/// See [`InProcessControl::notice`].
struct Notice {
    kernel: Kernel,
    key: Option<ResourceKey>,
}

impl Drop for Notice {
    fn drop(&mut self) {
        if let (Some(key), Ok(sched)) = (&self.key, self.kernel.sched()) {
            sched.lock_freed(key);
        }
        self.kernel.run_changed();
    }
}

impl ControlPort for InProcessControl {
    fn compiled_target<'a>(
        &'a self,
        hash: &'a Digest,
    ) -> BoxFuture<'a, Result<Arc<CompiledTarget>, Failure>> {
        Box::pin(async move {
            self.kernel
                .compiled_target_by_hash(&self.run.target, hash)
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn confirmed_reads(&self, hash: &Digest) -> a2m_provider::ConfirmedReads {
        self.kernel.confirmed_reads_kept(&self.run.target, hash)
    }

    fn decide<'a>(&'a self, question: &'a GuardQuestion) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let policy = self.kernel.policy().cloned().ok_or_else(|| {
                codes::busy(
                    codes::ENGINE_DEGRADED,
                    "No policy set is loaded, so nothing can be decided.",
                    "Call `doctor.run` for the fix.",
                )
            })?;
            let module = self
                .compiled_target
                .tool(&question.tool)
                .and_then(|tool| tool.module.clone())
                .unwrap_or_else(|| "main".to_owned());
            let mut context = Context::plain(self.run.workspace, question.environment.clone());
            context.effect = question.effect;
            context.hazard = question.hazard;
            context.records = question.records;
            context.toolset = self
                .kernel
                .toolset_for_decision(self.caller.toolset.as_ref())
                .await;
            context.caller_is_agent = self.caller.is_agent;
            context.acting_for = self.caller.acting_for.clone();
            let request = a2m_policy::Request {
                principal: self.caller.principal.clone(),
                question: Question::UseTool,
                resource: Resource::Tool(ToolRef {
                    target: self.run.target.clone(),
                    module: ModuleName::new(&module)?,
                    tool: question.tool.clone(),
                }),
                context,
                run: Some(self.run.id),
                diff_hash: None,
            };
            let limits = LimitCheck {
                principal: self.caller.principal.clone(),
                workspace: self.run.workspace,
                records: question.records,
                count_call: false,
            };
            // The decision is recorded whether it allows or refuses, so the
            // transaction commits either way. A read's is part of the read's
            // record, and the policy engine syncs any other.
            let asked = if question.writes {
                Durability::Synced
            } else {
                self.run_durability()
            };
            let durability = a2m_policy::Policy::durability_for(&request, asked);
            let decided = self
                .kernel
                .store()?
                .write(durability, move |tx| {
                    let decision = policy.decide(tx, &request);
                    if let Some(refusal) = decision.refusal.clone() {
                        return Ok(Err(refusal));
                    }
                    if !decision.allowed() {
                        return Ok(Err(codes::policy(
                            a2m_policy::NOT_GRANTED,
                            "Policy did not allow this call.",
                            "Ask an administrator for a grant on this tool.",
                        )));
                    }
                    Ok(policy.check_limits(tx, &limits))
                })
                .await?;
            decided.map_err(|failure| self.redacted(failure))
        })
    }

    fn session_lease<'a>(
        &'a self,
        want: &'a SessionWant,
    ) -> BoxFuture<'a, Result<SessionLease, Failure>> {
        Box::pin(async move {
            let keeper = self.kernel.keeper()?;
            let auth = self
                .surface_index(&want.surface)
                .and_then(|index| self.compiled_target.auth_of(index))
                .ok_or_else(|| {
                    codes::input(
                        a2m_auth::codes::AUTH_SETTINGS_INVALID,
                        format!("The surface `{}` declares no sign-in.", want.surface),
                        "Declare the surface in the target's auth file, then publish again.",
                    )
                })?;
            let published = !self.drafted();
            let entry = entry_of(
                &self.compiled_target,
                auth,
                &self.run.environment,
                published,
            );

            let settings = self.kernel.settings();
            let wait = if settings.text("engine.person") == Some("absent") {
                Wait::NoWait
            } else {
                let minutes = settings.int("sessions.login_wait_minutes").unwrap_or(5);
                match u64::try_from(minutes) {
                    Ok(0) | Err(_) => Wait::NoWait,
                    Ok(minutes) => Wait::Interactive(Duration::from_secs(minutes * 60)),
                }
            };
            let decided = self.run.decision.unwrap_or(self.caller.decision);
            let lease = keeper
                .lease(LeaseRequest {
                    key: SessionKey {
                        workspace: self.run.workspace,
                        target: self.run.target.clone(),
                        environment: self.run.environment.clone(),
                        identity: self.identity(),
                    },
                    entry: Arc::new(entry),
                    run: self.run.id,
                    decided,
                    acting_for: self.caller.person(),
                    wait,
                    headroom: want.headroom,
                    purpose: self.purpose,
                })
                .await
                .map_err(|failure| self.redacted(failure))?;
            // The session is checked with the probe of the published
            // version a run last leased it under.
            if published && self.purpose == Purpose::Run {
                self.kernel.note_session_check(
                    lease.session(),
                    crate::keeper::SessionCheckSource {
                        target: self.run.target.clone(),
                        compiled_target: self.run.target_version,
                        probe: auth.probe.clone(),
                    },
                );
            }
            Ok(lease)
        })
    }

    fn report_expiry<'a>(&'a self, lease: &'a SessionLease, sign: ExpirySign) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if let Ok(keeper) = self.kernel.keeper() {
                keeper.report(lease, sign).await;
            }
        })
    }

    fn rate<'a>(
        &'a self,
        surface: &'a SurfaceName,
        want: u32,
    ) -> BoxFuture<'a, Result<u32, Failure>> {
        Box::pin(async move {
            let sched = self.kernel.sched()?;
            let key = BudgetKey::surface(
                self.run.workspace,
                &self.run.target,
                &self.run.environment,
                surface.as_str(),
            )?;
            // The surface's own declared budget, set once; a surface that
            // declares none takes the scheduler's conservative default.
            if let Some(rate) = self
                .surface_index(surface)
                .and_then(|index| self.compiled_target.surface(index))
                .and_then(|surface| surface.rate)
                && !self.kernel.budget_noted(&key)
            {
                sched
                    .set_budget(
                        key.clone(),
                        RateLimit {
                            capacity: rate.requests.max(1),
                            refill: rate.requests.max(1),
                            per: Duration::from_millis(u64::from(rate.per_ms.max(1))),
                        },
                    )
                    .await?;
                // Noted only once it is set: a call dropped before that
                // sets it the next time.
                self.kernel.note_budget(&key);
            }
            sched
                .rate(&self.lease, &[key], want.max(1))
                .await
                .map(|grant| grant.requests)
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn store_preview<'a>(&'a self, preview: &'a Preview) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let fence = self.fence;
            let preview = preview.clone();
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    let mut ledger = tx.ledger();
                    ledger.plan_records(&fence, &preview.records)?;
                    ledger.store_diff(&fence, preview.diff, Some(preview.diff_blob))
                })
                .await
                .map_err(|failure| self.redacted(failure))
                .inspect(|()| self.kernel.run_changed())
        })
    }

    fn approval<'a>(&'a self, diff: &'a Digest) -> BoxFuture<'a, Result<Clearance, Failure>> {
        Box::pin(async move {
            let policy = self.kernel.policy().cloned().ok_or_else(|| {
                codes::busy(
                    codes::ENGINE_DEGRADED,
                    "No policy set is loaded, so no approval can be checked.",
                    "Call `doctor.run` for the fix.",
                )
            })?;
            let fence = self.fence;
            let run = self.run.id;
            let diff = *diff;
            // Unknown is off: only the setting read as true lets a
            // pre-approval begin a write.
            let pre_approval =
                self.kernel.settings().flag(crate::bounds::PRE_APPROVAL) == Some(true);
            let module = self
                .compiled_target
                .tool(&self.run.tool_name)
                .and_then(|tool| tool.module.clone())
                .unwrap_or_else(|| "main".to_owned());
            // The tool's hazard, from the compiled target: a hazard forbids
            // writing without a person, so the question must carry it. A tool
            // the compiled target does not hold is asked about with no record
            // count, and no pre-approval rule covers a run of unknown size.
            let hazard = self
                .compiled_target
                .tool(&self.run.tool_name)
                .and_then(|tool| match tool.runs {
                    ToolRuns::Operation(index) => self
                        .compiled_target
                        .operation(index)
                        .map(|found| found.hazard),
                    ToolRuns::Pipeline(index) => self
                        .compiled_target
                        .pipeline(index)
                        .map(|found| found.hazard),
                });
            let mut context = Context::plain(self.run.workspace, self.run.environment.clone());
            context.effect = self.run.effect;
            context.hazard = hazard.unwrap_or(a2m_core::Hazard::None);
            context.toolset = self
                .kernel
                .toolset_for_decision(self.caller.toolset.as_ref())
                .await;
            context.caller_is_agent = self.caller.is_agent;
            context.acting_for = self.caller.acting_for.clone();
            let known = hazard.is_some();
            let pipeline = self
                .compiled_target
                .tool(&self.run.tool_name)
                .is_some_and(|tool| matches!(tool.runs, ToolRuns::Pipeline(_)));
            // The test records the run's environment declares, when it is a
            // test environment: the policy engine is told whether every
            // record of the run is one of them (decision 0145). Only a
            // published version's word counts (decision 0273).
            let test_keys = test_record_keys(
                &self.compiled_target.environments,
                &self.run.environment,
                self.drafted(),
            );
            let mut request = a2m_policy::Request {
                principal: self.caller.principal.clone(),
                question: Question::WriteWithoutPerson,
                resource: Resource::Tool(ToolRef {
                    target: self.run.target.clone(),
                    module: ModuleName::new(&module)?,
                    tool: self.run.tool_name.clone(),
                }),
                context,
                run: Some(run),
                diff_hash: Some(diff),
            };
            // The autonomy level a person granted is one more fact of the
            // decision (spec section 227): the grants in force, the call's
            // scope, the limits, and the counts of writes that ran without a
            // person, all read in the transaction that decides.
            let facts = self.kernel.autonomy_facts()?;
            let mut call = a2m_policy::AutonomyCall::of(&request);
            call.project = self
                .caller
                .project
                .as_deref()
                .and_then(crate::autonomy::project_name);
            let workspace = self.run.workspace;
            let principal = self.caller.principal.id.to_string();
            // One transaction: the question "may this write proceed without
            // a person" is decided and recorded; then either that decision
            // or a person's approval, marked used here, clears the run, and
            // the ledger moves it to `running`. A run that nobody cleared
            // waits, and the recorded decision still commits.
            let cleared = self
                .kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    // How many records the run would write, as the ledger
                    // holds them: a pre-approval rule covers a run only up
                    // to its own record count.
                    let records = tx.ledger().records(run)?;
                    if known {
                        request.context.records = u32::try_from(records.len()).ok();
                    }
                    request.context.test_records = test_keys.as_ref().is_some_and(|keys| {
                        !records.is_empty() && records.iter().all(|row| keys.contains(&row.key))
                    });
                    let planned = u32::try_from(records.len()).unwrap_or(u32::MAX);
                    // A grant that cannot be weighed stops the write: the
                    // level is never decided with part of it unknown.
                    let fact = match facts.fact(tx, &call, pipeline.then_some(planned)) {
                        Ok(fact) => fact,
                        Err(failure) => return Ok(Err(failure)),
                    };
                    let decision = policy.decide_with(tx, &request, &fact);
                    // A pre-approval begins a write only where the
                    // installation lets one: with `policy.pre_approval` off
                    // every write waits for a person, whatever rule the
                    // set in force holds. A level a person granted is not a
                    // pre-approval rule, and that setting does not hold it
                    // back; each write it lets run is counted for the
                    // limits in the same transaction.
                    let pre_approved = decision.clearance();
                    let by_autonomy = decision
                        .rules
                        .iter()
                        .any(|rule| rule.as_str().starts_with("autonomy."));
                    if let Some(clearance) = pre_approved
                        && (pre_approval || by_autonomy)
                    {
                        if by_autonomy {
                            crate::autonomy::count_write(tx, workspace, run, planned)?;
                            // A write no person approved is in the audit
                            // log, with the level and the grant that let
                            // it run, written with the clearance itself.
                            tx.audit().append(&a2m_ledger::AuditEntry {
                                workspace,
                                actor: principal.clone(),
                                action: "autonomy.write".to_owned(),
                                subject: run.to_string(),
                                detail: json!({
                                    "level": fact.effective.level.as_str(),
                                    "grant": fact.effective.grant.map(|grant| grant.to_string()),
                                    "decision": decision.id.to_string(),
                                    "records": planned,
                                })
                                .to_string(),
                            })?;
                        }
                        tx.ledger().begin_writes(&fence, clearance)?;
                        return Ok(Ok((Clearance::Cleared, false)));
                    }
                    // A refusal stops the run here; it is not a wait. That
                    // is a kill switch, and it is a policy engine that
                    // could not decide: a decider that cannot decide never
                    // leaves the write to an approval (fail closed).
                    if let Outcome::Refused(refusal) = decision.outcome() {
                        return Ok(Err(refusal.clone()));
                    }
                    match policy.consume(tx, run, &diff) {
                        Ok(clearance) => {
                            tx.ledger().begin_writes(&fence, clearance)?;
                            Ok(Ok((Clearance::Cleared, false)))
                        }
                        Err(missing) if missing.code() == &a2m_policy::APPROVAL_MISSING => {
                            // The refusal to write without a person is a
                            // recorded decision; the run's own events name
                            // it, so that it can be explained later.
                            tx.ledger().append_event(
                                &fence,
                                EventKind::Need,
                                &json!({
                                    "needs": "approval",
                                    "decision": decision.id.to_string(),
                                    "diff": diff.to_string(),
                                    // The policy engine keeps the setting
                                    // too, so with it off no rule applies.
                                    "pre_approval": if pre_approved.is_some() || !pre_approval {
                                        "off by the setting `policy.pre_approval`"
                                    } else {
                                        "none applies"
                                    },
                                }),
                                None,
                            )?;
                            Ok(Ok((Clearance::Waits, false)))
                        }
                        // The run's approval is expired, used, revoked, or
                        // for another diff: it clears nothing, and the run
                        // waits for a person to approve its diff again
                        // (decision 0388). The refusal is named in the
                        // run's own events, beside the need it leaves.
                        Err(stale) if *stale.code() == a2m_policy::APPROVAL_STALE => {
                            tx.ledger().append_event(
                                &fence,
                                EventKind::Need,
                                &json!({
                                    "needs": "approval",
                                    "decision": decision.id.to_string(),
                                    "diff": diff.to_string(),
                                    "refused": stale.code().as_str(),
                                    "why": stale.message(),
                                }),
                                None,
                            )?;
                            Ok(Ok((Clearance::Waits, true)))
                        }
                        Err(stale) => Ok(Err(stale)),
                    }
                })
                .await?;
            let cleared = cleared.map(|(clearance, stale)| {
                if stale {
                    // What this process noted of an approval no longer
                    // holds, and the page it was given on has closed: the
                    // run's next answer asks for an approval afresh, with
                    // a new page.
                    self.kernel.inner.signals.forget(run);
                }
                clearance
            });
            if matches!(cleared, Ok(Clearance::Cleared)) {
                // The approval is used: the run no longer waits to be
                // resumed.
                self.kernel.inner.signals.forget(run);
            }
            self.kernel.run_changed();
            cleared.map_err(|failure| self.redacted(failure))
        })
    }

    fn lock<'a>(&'a self, record: RecordRef) -> BoxFuture<'a, Result<LockHeld, Failure>> {
        Box::pin(async move {
            let store = self.kernel.store()?;
            let sched = self.kernel.sched()?;
            let key = self.lock_key(record).await?;
            let fence = self.fence;
            loop {
                // The ticket is taken before the ledger is asked, so that a
                // release between the refusal and the wait is not missed.
                let ticket = sched.lock_ticket(&key);
                match store
                    .write(Durability::Synced, move |tx| {
                        tx.ledger().take_lock(&fence, record)
                    })
                    .await
                {
                    Ok(held) => return Ok(held),
                    Err(locked) if locked.code() == &a2m_ledger::codes::RECORD_LOCKED => {
                        sched
                            .wait_lock(&self.lease, ticket, LOCK_WAIT)
                            .await
                            .map_err(|failure| self.redacted(failure))?;
                    }
                    Err(other) => return Err(self.redacted(other)),
                }
            }
        })
    }

    fn intend<'a>(
        &'a self,
        intents: Vec<RecordIntent>,
    ) -> BoxFuture<'a, Result<Vec<IntentToken>, Failure>> {
        Box::pin(async move {
            // Fail closed: no ledger, no write. The intents are durable
            // before a token exists.
            self.kernel
                .store()?
                .store_intents(&self.fence, intents)
                .await
                .map_err(|failure| self.redacted(failure))
                .inspect(|_| self.kernel.run_changed())
        })
    }

    fn acted<'a>(
        &'a self,
        token: IntentToken,
        acted: Acted,
    ) -> BoxFuture<'a, Result<ActedToken, Failure>> {
        Box::pin(async move {
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    tx.ledger().mark_acted(token, acted)
                })
                .await
                .map_err(|failure| self.redacted(failure))
                .inspect(|_| self.kernel.run_changed())
        })
    }

    fn verified<'a>(
        &'a self,
        token: &'a ActedToken,
        read_back: ReadBack,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            // The ledger releases the record's lock in the transaction
            // that marks it verified; a run waiting for it is told as this
            // call ends.
            let _notice = self.notice(token.record()).await;
            self.kernel
                .store()?
                .store_verified(token, read_back)
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn keep_capture<'a>(&'a self, capture: KeptCapture) -> BoxFuture<'a, Result<BlobRef, Failure>> {
        Box::pin(async move {
            // A step's capture is evidence of the run, of the short class:
            // a blob in the evidence space, sealed for the run's person,
            // kept, as traces are: nothing is deleted yet, and the setting
            // `evidence.trace_retention_days` is not built (decision 0236).
            // Its bytes passed the redactor and the run's capture level in
            // the engine; the name is redacted again here, as everything
            // stored is.
            let kind = if capture.media_type.starts_with("image/") {
                BlobKind::Screenshot
            } else {
                BlobKind::Exchange
            };
            let redact = self.kernel.redact();
            let blob = self
                .evidence(Evidence {
                    kind,
                    class: RetentionClass::Short,
                    bytes: capture.bytes,
                })
                .await?;
            // What ties it to the run: an event of the run, durable before
            // this call returns, so that a capture taken before a
            // committing step is in the store before that step is sent.
            let payload = json!({
                "capture": redact.redact(&capture.name),
                "media_type": redact.redact(&capture.media_type),
                "pass": capture.pass,
                "phase": match capture.phase {
                    Phase::Act => "act",
                    Phase::Confirm => "confirm",
                    Phase::ReadBack => "read_back",
                },
                "position": capture.step,
                "step": capture.record.map(|record| record.step_seq),
                "record": capture.record.map(|record| record.record_seq),
                "digest": blob.digest().to_string(),
            });
            let fence = self.fence;
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    tx.ledger()
                        .append_event(&fence, EventKind::Need, &payload, Some(blob))
                        .map(|_| ())
                })
                .await
                .map_err(|failure| self.redacted(failure))?;
            Ok(blob)
        })
    }

    fn project_folder(&self) -> Option<std::path::PathBuf> {
        self.caller.project.clone()
    }

    fn discovery_files(&self) -> std::collections::BTreeMap<String, String> {
        self.discovery_files.clone()
    }

    fn step_observed(&self, step: &a2m_core::Step, observed: Option<&a2m_core::Values>) {
        // Kept only for a trial a fixture is being recorded from.
        crate::fixture::observed(&self.kernel, self.run.input_hash, step, observed);
    }

    fn other_records(
        &self,
        operation: &a2m_core::OperationName,
        asking: RecordRef,
    ) -> Option<Arc<dyn a2m_provider::OtherRecords>> {
        let store = self.kernel.store().ok()?.clone();
        Some(Arc::new(StoredOthers {
            store,
            workspace: self.run.workspace,
            principal: self.run.principal,
            operation: operation.clone(),
            asking,
        }))
    }

    fn acknowledged<'a>(
        &'a self,
        token: &'a ActedToken,
        evidence: Option<BlobRef>,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            // The ledger releases the record's lock in the transaction that
            // ends it; a run waiting for it is told as this call ends.
            let _notice = self.notice(token.record()).await;
            // The ledger requires the answer's evidence: where the engine
            // could not keep it, the record stays in doubt (decision 0172).
            let evidence = evidence.ok_or_else(|| {
                Failure::new(
                    FailureClass::Busy,
                    a2m_engine::codes::ACKNOWLEDGEMENT_NOT_KEPT,
                    "The system's answer could not be kept, so the record cannot end on it and stays in doubt.",
                    "Look at the system; the run stops until the record is settled.",
                )
            })?;
            self.kernel
                .store()?
                .store_acknowledged(token, evidence)
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn failed<'a>(
        &'a self,
        record: RecordRef,
        why: &'a Failure,
        evidence: Option<BlobRef>,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let fence = self.fence;
            let why = self.redacted(why.clone());
            // A record fails from `planned` as well, when the record it
            // depends on failed: it holds no lock then, and the notice
            // costs nothing.
            let _notice = self.notice(record).await;
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    tx.ledger().mark_failed(&fence, record, &why, evidence)
                })
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn settle<'a>(
        &'a self,
        record: RecordRef,
        seen: Reconciled,
    ) -> BoxFuture<'a, Result<Settled, Failure>> {
        Box::pin(async move {
            let fence = self.fence;
            let _notice = self.notice(record).await;
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    tx.ledger().settle(&fence, record, seen)
                })
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    fn send<'a>(&'a self, event: EngineEvent) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let store = self.kernel.store()?;
            let fence = self.fence;
            let run = self.run.id;
            let sent = match event {
                EngineEvent::Moved(to) => {
                    store
                        .write(self.run_durability(), move |tx| {
                            let mut ledger = tx.ledger();
                            // The engine says `validating` before it has the
                            // compiled target, and may say a state the run is
                            // already in: that is no move.
                            if ledger.run(run)?.state == to {
                                return Ok(());
                            }
                            ledger.set_state(&fence, to, None)
                        })
                        .await
                }
                EngineEvent::StepStarted {
                    step_seq,
                    operation,
                } => {
                    let payload = json!({"step": step_seq, "operation": operation.as_str()});
                    store
                        .write(Durability::Relaxed, move |tx| {
                            tx.ledger()
                                .append_event(&fence, EventKind::StepStarted, &payload, None)
                                .map(|_| ())
                        })
                        .await
                }
                EngineEvent::BindingChosen {
                    operation,
                    mode,
                    provider,
                    provider_version,
                    provider_digest,
                    passed_over,
                    ..
                } => {
                    let payload = json!({
                        "operation": operation.as_str(),
                        "mode": mode.as_str(),
                        "provider": provider,
                        "provider_version": provider_version.to_string(),
                        "provider_digest": provider_digest.to_string(),
                        "passed_over": passed_over.iter().map(|passed| json!({
                            "mode": passed.mode.as_str(),
                            "class": passed.class.as_str(),
                            "code": passed.code.as_str(),
                        })).collect::<Vec<_>>(),
                    });
                    store
                        .write(Durability::Relaxed, move |tx| {
                            tx.ledger()
                                .append_event(&fence, EventKind::BindingChosen, &payload, None)
                                .map(|_| ())
                        })
                        .await
                }
                EngineEvent::BeforeCommit { record, outputs } => {
                    let payload = json!({
                        "before_commit": true,
                        "step": record.step_seq,
                        "record": record.record_seq,
                    });
                    store
                        .write(Durability::Synced, move |tx| {
                            tx.ledger()
                                .append_event(&fence, EventKind::Need, &payload, Some(outputs))
                                .map(|_| ())
                        })
                        .await
                }
                EngineEvent::Result { values, coverage } => {
                    self.store_result(&values, coverage).await
                }
                EngineEvent::BindingHealth {
                    operation,
                    mode,
                    surface,
                    failure,
                    knowledge,
                } => {
                    // The sign is kept as a run event, and the knowledge it
                    // names as a drift mark of the target: kept after a
                    // drift, lifted after a canary's pass (decision 0380).
                    // Both in one transaction, synced, so a drift that was
                    // seen is never lost before the next job is filled.
                    let payload = json!({
                        "binding_health": true,
                        "operation": operation.as_str(),
                        "mode": mode.as_str(),
                        "surface": surface.as_str(),
                        "class": failure.as_ref().map(|(class, _)| class.as_str()),
                        "code": failure.as_ref().map(|(_, code)| code.as_str()),
                    });
                    let workspace = self.run.workspace;
                    let target = self.compiled_target.header.target.as_str().to_owned();
                    store
                        .write(Durability::Synced, move |tx| {
                            tx.ledger()
                                .append_event(&fence, EventKind::Need, &payload, None)?;
                            match &failure {
                                Some((FailureClass::Drift, code)) => crate::drift::keep(
                                    tx,
                                    &crate::drift::Found {
                                        workspace,
                                        target: &target,
                                        run,
                                        operation: &operation,
                                        mode: &mode,
                                        surface: &surface,
                                        code,
                                    },
                                    &knowledge,
                                ),
                                Some(_) => Ok(()),
                                None => crate::drift::lift(
                                    tx, workspace, &target, &surface, &mode, &knowledge,
                                ),
                            }
                        })
                        .await?;
                    // Whether a listed tool is marked unavailable may have
                    // changed with the marks.
                    self.kernel.tool_lists_changed();
                    Ok(())
                }
                EngineEvent::VerifiedDiffers { evidence, .. } => {
                    store
                        .write(Durability::Synced, move |tx| {
                            tx.ledger().late_evidence(run, evidence).map(|_| ())
                        })
                        .await
                }
                EngineEvent::Discovered {
                    surface,
                    provider,
                    discoverer,
                    findings,
                    report,
                } => {
                    // Each finding was checked against its provider's
                    // manifest by the sandbox; the store names it by the
                    // digest of its content. What the discoverer reported,
                    // and which findings were its, is kept beside it for
                    // the scout (decision 0170).
                    let workspace = self.run.workspace;
                    let target = self.run.target.clone();
                    let run = self.run.id;
                    let ids: Vec<String> = findings
                        .iter()
                        .map(|finding| finding.id().to_string())
                        .collect();
                    let ended = crate::handlers::discovery_report_json(&report);
                    store
                        .write(Durability::Synced, move |tx| {
                            for finding in &findings {
                                tx.findings().put(&workspace, &target, finding)?;
                            }
                            let now = tx.now().as_unix_millis();
                            tx.tables(a2m_ledger::Owner::Actions).execute(
                                "INSERT INTO actions_discovery_results
                                    (run_id, provider, discoverer, surface, findings, report, sent_at)
                                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                                 ON CONFLICT (run_id, provider, discoverer)
                                 DO UPDATE SET findings = excluded.findings,
                                     report = excluded.report, sent_at = excluded.sent_at",
                                &[
                                    a2m_ledger::SqlValue::from(run.to_string()),
                                    a2m_ledger::SqlValue::from(provider.as_str()),
                                    a2m_ledger::SqlValue::from(discoverer.as_str()),
                                    a2m_ledger::SqlValue::from(surface.as_str()),
                                    a2m_ledger::SqlValue::from(json!(ids).to_string()),
                                    a2m_ledger::SqlValue::from(ended.to_string()),
                                    a2m_ledger::SqlValue::from(now),
                                ],
                            )?;
                            Ok(())
                        })
                        .await
                }
                EngineEvent::Trace(trace) => {
                    let blob = self
                        .evidence(Evidence {
                            kind: BlobKind::Trace,
                            class: RetentionClass::Long,
                            bytes: trace.bytes,
                        })
                        .await?;
                    store
                        .write(Durability::Relaxed, move |tx| {
                            tx.ledger().store_trace(run, blob)
                        })
                        .await
                }
            };
            self.kernel.run_changed();
            sent.map_err(|failure| self.redacted(failure))
        })
    }

    fn evidence<'a>(&'a self, blob: Evidence) -> BoxFuture<'a, Result<BlobRef, Failure>> {
        Box::pin(async move {
            self.kernel
                .store()?
                .blobs()
                .put_as(
                    NewBlob {
                        workspace: self.run.workspace,
                        owner: OwnerRef::of(&self.identity()),
                        kind: blob.kind,
                        class: blob.class,
                        plain: blob.bytes,
                    },
                    self.run_durability(),
                )
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    /// The ledger keeps how a binding in shadow compared (decision 0207).
    /// The engine asks only for a live read that is not a try, a test, or a
    /// pinned call; the ledger refuses anything else on its own.
    fn keeps_shadow(&self) -> bool {
        true
    }

    fn shadow<'a>(&'a self, compared: ShadowCompared) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let comparison = ShadowComparison {
                fence: self.fence,
                operation: compared.operation,
                binding: compared.shadow.digest,
                mode: compared.shadow.mode,
                position: u32::try_from(compared.shadow.position).unwrap_or(u32::MAX),
                against: compared.verified.digest,
                writes: compared.writes,
                outcome: compared.outcome,
                input: compared.input,
                requests: compared.requests,
            };
            self.kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    tx.shadow().record(&comparison).map(|_| ())
                })
                .await
                .map_err(|failure| self.redacted(failure))
        })
    }

    /// A binding in shadow's budget: all at once or nothing, never waiting,
    /// and leaving callers' own reads the share a watch's check leaves them
    /// (decisions 0247 and 0251).
    fn shadow_rate<'a>(
        &'a self,
        surface: &'a SurfaceName,
        want: u32,
    ) -> BoxFuture<'a, Result<bool, Failure>> {
        Box::pin(async move {
            let sched = self.kernel.sched()?;
            let key = BudgetKey::surface(
                self.run.workspace,
                &self.run.target,
                &self.run.environment,
                surface.as_str(),
            )?;
            // The surface's own declared budget, set once, as `rate` sets it.
            if let Some(rate) = self
                .surface_index(surface)
                .and_then(|index| self.compiled_target.surface(index))
                .and_then(|surface| surface.rate)
                && !self.kernel.budget_noted(&key)
            {
                sched
                    .set_budget(
                        key.clone(),
                        RateLimit {
                            capacity: rate.requests.max(1),
                            refill: rate.requests.max(1),
                            per: Duration::from_millis(u64::from(rate.per_ms.max(1))),
                        },
                    )
                    .await?;
                self.kernel.note_budget(&key);
            }
            let reserve = sched.settings().watch.reserve_percent;
            sched
                .rate_now(&self.lease, &[key], want.max(1), reserve)
                .await
                .map(|grant| grant.is_some())
                .map_err(|failure| self.redacted(failure))
        })
    }
}

impl InProcessControl {
    async fn store_result(&self, values: &Values, coverage: Coverage) -> Result<(), Failure> {
        // Everything leaving passes the redactor; the stored result is what
        // a later `run.get` returns.
        let redacted = self.kernel.redact().redact_values(values);
        // A trial a fixture is recorded from keeps its result short: the
        // values are the system's, unscrubbed (audit finding FX-6).
        let recording = self
            .kernel
            .inner
            .recordings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&self.run.input_hash);
        let blob = self
            .evidence(Evidence {
                kind: BlobKind::Result,
                class: if recording {
                    RetentionClass::Short
                } else {
                    RetentionClass::Long
                },
                bytes: encode_values(&redacted)?,
            })
            .await?;
        let fence = self.fence;
        self.kernel
            .store()?
            .write(self.run_durability(), move |tx| {
                tx.ledger().store_result(&fence, blob, coverage)
            })
            .await
    }

    /// Applies a job's outcome to the run, under the job's lease.
    pub(crate) async fn apply(&self, to: RunState, why: Option<Failure>) -> Result<(), Failure> {
        let fence = self.fence;
        let run = self.run.id;
        let why = why.map(|why| self.redacted(why));
        let moved = self
            .kernel
            .store()?
            .write(self.run_durability(), move |tx| {
                let mut ledger = tx.ledger();
                let row = ledger.run(run)?;
                let state = row.state;
                // A run that ended while the job was in hand, declined at
                // the desk or cancelled, stays as it ended. A stopped run
                // stopped again for another reason takes the new failure.
                let same_failure = row.failure.as_ref().map(|(class, code)| (*class, code))
                    == why.as_ref().map(|why| (why.class(), why.code()));
                if (state == to && (to != RunState::Stopped || same_failure)) || state.is_final() {
                    return Ok(());
                }
                ledger.set_state(&fence, to, why.as_ref())
            })
            .await;
        self.kernel.run_changed();
        moved
    }
}

/// Whether a failure class means a write may have been sent.
pub(crate) const fn may_have_written(class: FailureClass) -> bool {
    matches!(class, FailureClass::PossibleCommit)
}

/// The answer to a driver's question whether another record of an
/// operation holds a value (decision 0196): the values recorded before the
/// commit point of every other record of the operation in the workspace,
/// as the ledger stored them, compared by [`a2m_provider::recorded_digest`].
/// It names the record that holds the value and never hands a value out.
/// Where any candidate's value under the name was masked by the redactor,
/// or a stored value cannot be read, it cannot tell. Only the attempt of
/// each record that may have landed counts (`Ledger::recorded_before_commit`,
/// audit finding OR-1). A record of another person's run is never named to
/// the driver: the contract's answer that names one is given only for the
/// asking person's own runs, and for another's the answer is that it cannot
/// tell, which a driver takes as "may be held", so that nothing shown to the
/// caller names another person's run. At most [`OTHERS_MOST`] stored values
/// are opened; beyond them it cannot tell.
struct StoredOthers {
    store: a2m_ledger::Store,
    workspace: a2m_core::WorkspaceId,
    /// The person whose run asks.
    principal: a2m_core::PrincipalId,
    operation: a2m_core::OperationName,
    asking: RecordRef,
}

/// The most stored values one question opens.
const OTHERS_MOST: usize = 4_096;

/// What a driver is told of a record that holds the value: the record, when
/// its run is the asking person's own; that it cannot tell, otherwise, so
/// that no other person's run or record is named (audit finding OR-1).
fn told(
    asking: a2m_core::PrincipalId,
    holder: a2m_core::PrincipalId,
    record: RecordRef,
) -> a2m_provider::RecordedElsewhere {
    if asking == holder {
        a2m_provider::RecordedElsewhere::Held(record)
    } else {
        a2m_provider::RecordedElsewhere::CannotTell
    }
}

impl a2m_provider::OtherRecords for StoredOthers {
    fn holding<'a>(
        &'a self,
        name: &'a str,
        value: Digest,
    ) -> BoxFuture<'a, a2m_provider::RecordedElsewhere> {
        use a2m_provider::RecordedElsewhere;
        Box::pin(async move {
            let (workspace, operation) = (self.workspace, self.operation.clone());
            let Ok(rows) = self
                .store
                .read(move |tx| tx.ledger().recorded_before_commit(&workspace, &operation))
                .await
            else {
                return RecordedElsewhere::CannotTell;
            };
            if rows.len() > OTHERS_MOST {
                return RecordedElsewhere::CannotTell;
            }
            let mut held = None;
            for (record, blob) in rows {
                if record == self.asking {
                    continue;
                }
                let Ok(opened) = self.store.blobs().get(&blob).await else {
                    return RecordedElsewhere::CannotTell;
                };
                let Ok(values) = a2m_engine::decode_values(opened.expose()) else {
                    return RecordedElsewhere::CannotTell;
                };
                let Some(found) = values.get(name) else {
                    continue;
                };
                // A masked value names nothing that can be compared: the
                // value asked about may be the one the mask stands for.
                if matches!(found, a2m_core::Value::Text(text) if text.contains(a2m_core::REDACTED))
                {
                    return RecordedElsewhere::CannotTell;
                }
                if held.is_none() && a2m_provider::recorded_digest(found) == value {
                    held = Some(record);
                }
            }
            let Some(record) = held else {
                return RecordedElsewhere::NotHeld;
            };
            let Ok(holder) = self.store.read(move |tx| tx.ledger().run(record.run)).await else {
                return RecordedElsewhere::CannotTell;
            };
            told(self.principal, holder.principal, record)
        })
    }
}

/// The test records `environment` declares, when the compiled target is a
/// published version's and declares that environment a test copy. A draft's
/// word that an environment is a test copy counts for nothing: an agent may
/// write a draft (finding C1 of the sixth audit, decision 0273).
fn test_record_keys(
    environments: &[a2m_core::CompiledEnvironment],
    environment: &a2m_core::Environment,
    drafted: bool,
) -> Option<Vec<a2m_core::RecordKey>> {
    environments
        .iter()
        .find(|declared| declared.name == *environment)
        .filter(|declared| !drafted && declared.kind == a2m_core::EnvironmentKind::Test)
        .map(|declared| declared.test_records.clone())
}

#[cfg(test)]
mod told_tests {
    use super::*;

    #[test]
    fn a_record_of_another_persons_run_is_never_named_to_a_driver() {
        let (one, two) = (
            a2m_core::PrincipalId::from_bytes([1; 16]),
            a2m_core::PrincipalId::from_bytes([2; 16]),
        );
        let record = RecordRef {
            run: a2m_core::RunId::from_bytes([3; 16]),
            step_seq: 0,
            record_seq: 0,
        };
        assert_eq!(
            told(one, one, record),
            a2m_provider::RecordedElsewhere::Held(record)
        );
        assert_eq!(
            told(one, two, record),
            a2m_provider::RecordedElsewhere::CannotTell
        );
    }

    /// Finding C1 of the sixth audit, the registry's half: a draft that
    /// declares its environment a test copy gets no test-record treatment;
    /// a published version that declares it so does.
    #[test]
    fn a_drafts_test_environment_gives_no_test_records() {
        let staging = a2m_core::Environment::new("staging").unwrap();
        let key = a2m_core::RecordKey::new(vec![a2m_core::Value::Text("T-1".to_owned())]).unwrap();
        let environments = [a2m_core::CompiledEnvironment {
            name: staging.clone(),
            kind: a2m_core::EnvironmentKind::Test,
            addresses: Vec::new(),
            test_records: vec![key.clone()],
            approve_writes: None,
        }];
        assert_eq!(
            test_record_keys(&environments, &staging, false),
            Some(vec![key])
        );
        assert_eq!(test_record_keys(&environments, &staging, true), None);
    }
}

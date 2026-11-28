//! The autonomy decision core: which autonomy level a person granted for a
//! call, and what that level makes of the call (spec section 227, decision
//! 0505).
//!
//! Everything here is a pure function over facts the caller brings: the
//! grants, the call, the moment, the counts of writes. It reads no clock,
//! no store, and no file. The grant flow, the storage of grants in the
//! ledger, `autonomy.request`, the presets, and the command are
//! `a2m-actions`' to build over it.
//!
//! The level is one more fact the policy engine reads
//! ([`crate::Policy::decide_with`]). It only decides whether a person's
//! approval is still needed: the kill switch, the guardrails, the grants of
//! the policy set, the toolsets, and the effect ceilings decide first, and
//! no level lets through what one of them forbids.

use a2m_core::{
    AutonomyLevel, EffectClass, Environment, Failure, GrantId, Hazard, OperationName, PrincipalId,
    TargetName, Timestamp,
};
use serde::{Deserialize, Serialize};

use crate::failure;
use crate::model::{ConnectionName, ProjectName, Request, Resource, ToolsetName, word};

word! {
    /// Where a grant came from (spec section 227, "How a grant is made").
    GrantSource {
        /// A person made it, proved as an approval is proved: the operating
        /// system's presence prompt, or a passkey on the home server.
        Presence => "presence",
        /// The installation's `autonomy.toml`, which only an administrator
        /// can change, on a headless run.
        InstallationFile => "installation_file",
    }
}

word! {
    /// The kinds of scope a grant can name, from the narrowest to the
    /// widest. Of the grants that match a call, the one of the narrowest
    /// kind wins; the declared order is that order, so the lesser of two
    /// kinds is the narrower.
    ///
    /// An environment is narrower than a target so that a grant for a
    /// whole target never reaches into an environment a person fenced off:
    /// "`full` for the target, `ask` for `production`" asks in production.
    /// An operation is narrower still, because it names one tool, which is
    /// the most deliberate grant a person makes.
    ScopeKind {
        /// One operation or pipeline, by its tool name.
        Operation => "operation",
        /// One environment of every target, such as `production`.
        Environment => "environment",
        /// One target.
        Target => "target",
        /// One toolset.
        Toolset => "toolset",
        /// One caller connection.
        Connection => "caller_connection",
        /// One project.
        Project => "project",
        /// Every call.
        Default => "default",
    }
}

/// What a grant applies to: one scope of [`ScopeKind`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name")]
pub enum AutonomyScope {
    /// Every call.
    #[serde(rename = "default")]
    Default,
    /// The calls of one project.
    #[serde(rename = "project")]
    Project(ProjectName),
    /// The calls of one target's tools.
    #[serde(rename = "target")]
    Target(TargetName),
    /// The calls in one environment, of any target.
    #[serde(rename = "environment")]
    Environment(Environment),
    /// The calls through one toolset.
    #[serde(rename = "toolset")]
    Toolset(ToolsetName),
    /// The calls of one operation or pipeline.
    #[serde(rename = "operation")]
    Operation(OperationName),
    /// The calls over one caller connection.
    #[serde(rename = "caller_connection")]
    Connection(ConnectionName),
}

impl AutonomyScope {
    /// The kind of the scope.
    #[must_use]
    pub const fn kind(&self) -> ScopeKind {
        match self {
            Self::Default => ScopeKind::Default,
            Self::Project(_) => ScopeKind::Project,
            Self::Target(_) => ScopeKind::Target,
            Self::Environment(_) => ScopeKind::Environment,
            Self::Toolset(_) => ScopeKind::Toolset,
            Self::Operation(_) => ScopeKind::Operation,
            Self::Connection(_) => ScopeKind::Connection,
        }
    }

    /// Whether the scope covers `call`. A scope that names something the
    /// call does not carry does not cover it.
    #[must_use]
    pub fn covers(&self, call: &AutonomyCall) -> bool {
        match self {
            Self::Default => true,
            Self::Project(name) => call.project.as_ref() == Some(name),
            Self::Target(name) => call.target.as_ref() == Some(name),
            Self::Environment(name) => call.environment.as_ref() == Some(name),
            Self::Toolset(name) => call.toolset.as_ref() == Some(name),
            Self::Operation(name) => call.operation.as_ref() == Some(name),
            Self::Connection(name) => call.connection.as_ref() == Some(name),
        }
    }
}

/// One autonomy grant: a level a person set at a scope, until an expiry.
///
/// Stored by `a2m-actions` in the engine's ledger with what made it. A
/// grant is a person's act; nothing in this crate makes one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyGrant {
    /// The grant.
    pub id: GrantId,
    /// The level it sets.
    pub level: AutonomyLevel,
    /// What it applies to.
    pub scope: AutonomyScope,
    /// An expression over the records of a call that narrows the grant to
    /// the records it matches. Kept as written; record filters are not
    /// built, so a grant that names one is refused by name
    /// (`autonomy_record_filter_not_built`) wherever it would count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_filter: Option<String>,
    /// The moment it stops counting. Every grant of an elevated level has
    /// one; a grant of `ask`, `read-only`, or `dry-run` may have none.
    pub expires_at: Option<Timestamp>,
    /// The person who granted it.
    pub granted_by: PrincipalId,
    /// When it was granted. It counts from this moment.
    pub granted_at: Timestamp,
    /// Where it came from.
    pub source: GrantSource,
}

impl AutonomyGrant {
    /// Whether the grant is well formed and can be built: what the grant
    /// flow checks before it stores one.
    ///
    /// # Errors
    ///
    /// `policy`/`autonomy_record_filter_not_built` when it names a record
    /// filter. `input`/`schema_invalid` when it is of an elevated level and
    /// has no expiry, or when it expires before it is granted.
    pub fn check(&self) -> Result<(), Failure> {
        if self.record_filter.is_some() {
            return Err(failure::autonomy_record_filter_not_built());
        }
        match self.expires_at {
            None if self.level.is_elevated() => Err(failure::invalid(
                format!("A grant of `{}` must expire.", self.level),
                "Give the grant an expiry; `full` lasts 24 hours by default and `trusted` 7 days.",
            )),
            Some(at) if at <= self.granted_at => Err(failure::invalid(
                "The grant expires before it is granted.",
                "Give the grant an expiry after the moment it is granted.",
            )),
            _ => Ok(()),
        }
    }

    /// Whether the grant counts at `now`: granted at or before it, and not
    /// yet expired. A grant expires at its expiry, not after it.
    #[must_use]
    pub fn in_force_at(&self, now: Timestamp) -> bool {
        self.granted_at <= now && self.expires_at.is_none_or(|at| now < at)
    }
}

/// The facts of a call that a grant's scope is matched against. Each is
/// `None` where the call does not carry it; a scope that names it then does
/// not cover the call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutonomyCall {
    /// The project the call comes from.
    pub project: Option<ProjectName>,
    /// The target of the tool.
    pub target: Option<TargetName>,
    /// The environment the call runs in.
    pub environment: Option<Environment>,
    /// The toolset the call came through.
    pub toolset: Option<ToolsetName>,
    /// The tool's name.
    pub operation: Option<OperationName>,
    /// The caller connection the call came over.
    pub connection: Option<ConnectionName>,
}

impl AutonomyCall {
    /// The facts a policy request already carries: the target and the tool
    /// of a request about a tool, its environment, and its toolset. The
    /// project and the caller connection are the caller's to add.
    #[must_use]
    pub fn of(request: &Request) -> Self {
        let (target, operation) = match &request.resource {
            Resource::Tool(tool) => (Some(tool.target.clone()), Some(tool.tool.clone())),
            _ => (None, None),
        };
        Self {
            project: None,
            target,
            environment: Some(request.context.environment.clone()),
            toolset: request.context.toolset.clone(),
            operation,
            connection: None,
        }
    }
}

word! {
    /// How the effective level was found.
    Resolution {
        /// No grant in force covers the call, so the level is `ask`.
        NoGrant => "no_grant",
        /// One grant was the narrowest that covers the call.
        Narrowest => "narrowest_grant",
        /// Several grants of the same narrowest kind cover the call; the
        /// lowest level of them holds.
        LowerOfATie => "lower_of_a_tie",
    }
}

/// The level in force for one call, and the grant that set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EffectiveLevel {
    /// The level.
    pub level: AutonomyLevel,
    /// The grant that set it; `None` when no grant covers the call.
    pub grant: Option<GrantId>,
    /// The kind of scope it was granted at; `default` when no grant does.
    pub scope: ScopeKind,
    /// How it was found.
    pub reason: Resolution,
}

impl EffectiveLevel {
    /// The level when no grant covers a call: `ask`.
    #[must_use]
    pub const fn ask() -> Self {
        Self {
            level: AutonomyLevel::Ask,
            grant: None,
            scope: ScopeKind::Default,
            reason: Resolution::NoGrant,
        }
    }
}

word! {
    /// What a level makes of one call.
    AutonomyOutcome {
        /// The call is refused: `read-only` on a write.
        Refuse => "refuse",
        /// The call waits for a person's approval, as it always did.
        Ask => "ask",
        /// The call runs without a person.
        Run => "run",
        /// The call is planned and previewed, and nothing is sent:
        /// `dry-run` on a write.
        Preview => "preview",
    }
}

word! {
    /// What happens to a write that would run without a person once a
    /// limit is reached (`autonomy.limits.at_limit`).
    AtLimit {
        /// The write is refused.
        Stop => "stop",
        /// The write asks for a person.
        Ask => "ask",
        /// The write asks for a person, as under `ask`, until the counts
        /// are under the limits again. The default.
        DropToAsk => "drop_to_ask",
    }
}

word! {
    /// The limits on writes that run without a person (spec section 227,
    /// group 3).
    LimitName {
        /// Writes in one run.
        WritesPerRun => "writes_per_run",
        /// Writes in one hour.
        WritesPerHour => "writes_per_hour",
        /// Writes in one day.
        WritesPerDay => "writes_per_day",
        /// Records one pipeline run writes.
        RecordsPerPipeline => "records_per_pipeline",
    }
}

/// The limits on writes that run without a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyLimits {
    /// The most writes without a person in one run. Default 100.
    pub writes_per_run: u32,
    /// The most in one hour. Default 500.
    pub writes_per_hour: u32,
    /// The most in one day. Default 2,000.
    pub writes_per_day: u32,
    /// The most records one pipeline run writes without a person. Default 100.
    pub records_per_pipeline: u32,
    /// What a write that reaches a limit becomes. Default `drop_to_ask`.
    pub at_limit: AtLimit,
}

impl Default for AutonomyLimits {
    fn default() -> Self {
        Self {
            writes_per_run: 100,
            writes_per_hour: 500,
            writes_per_day: 2_000,
            records_per_pipeline: 100,
            at_limit: AtLimit::DropToAsk,
        }
    }
}

/// The counts the caller keeps of writes that ran without a person, as they
/// stand before the write in question.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WriteCounts {
    /// Writes already run without a person in this run.
    pub this_run: u32,
    /// In the last hour.
    pub this_hour: u32,
    /// In the last day.
    pub this_day: u32,
    /// For a pipeline run: the records it writes, this write's included.
    /// `None` for an operation.
    pub pipeline_records: Option<u32>,
}

impl WriteCounts {
    /// The first limit the write in question would pass, if any. A write
    /// count is at its limit when the writes already run equal it, so the
    /// write would be one more; the records of a pipeline run are over
    /// their limit when they exceed it.
    #[must_use]
    pub fn reached(&self, limits: &AutonomyLimits) -> Option<LimitName> {
        if self.this_run >= limits.writes_per_run {
            Some(LimitName::WritesPerRun)
        } else if self.this_hour >= limits.writes_per_hour {
            Some(LimitName::WritesPerHour)
        } else if self.this_day >= limits.writes_per_day {
            Some(LimitName::WritesPerDay)
        } else if self
            .pipeline_records
            .is_some_and(|records| records > limits.records_per_pipeline)
        {
            Some(LimitName::RecordsPerPipeline)
        } else {
            None
        }
    }
}

/// What the autonomy level makes of one call, limits counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AutonomyStep {
    /// The level in force.
    pub level: AutonomyLevel,
    /// What it makes of the call.
    pub outcome: AutonomyOutcome,
    /// The limit that changed the outcome, if one did.
    pub limit: Option<LimitName>,
}

impl AutonomyStep {
    /// The name of the rule a decision records when this step changed its
    /// answer: `autonomy.<level>`, or `autonomy.limit.<limit>`.
    #[must_use]
    pub fn rule(&self) -> String {
        match self.limit {
            Some(limit) => format!("autonomy.limit.{limit}"),
            None => format!("autonomy.{}", self.level.as_str().replace('-', "_")),
        }
    }
}

/// Everything the policy engine needs to weigh the autonomy level of one
/// decision: the level in force, the limits, and the counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutonomyFact {
    /// The level in force for the call, from [`Autonomy::resolve`].
    pub effective: EffectiveLevel,
    /// The limits in force.
    pub limits: AutonomyLimits,
    /// The counts of writes without a person so far.
    pub counts: WriteCounts,
}

impl Default for EffectiveLevel {
    fn default() -> Self {
        Self::ask()
    }
}

impl AutonomyFact {
    /// The fact of a call no grant covers: `ask`, which changes no decision.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// What the level makes of a call of this effect class and hazard, or
    /// of a publish, with the limits counted.
    #[must_use]
    pub fn step(&self, effect: EffectClass, hazard: Hazard, publish: bool) -> AutonomyStep {
        let level = self.effective.level;
        let outcome = Autonomy::outcome(level, effect, hazard, publish);
        let (outcome, limit) =
            Autonomy::limit(outcome, effect, publish, &self.counts, &self.limits);
        AutonomyStep {
            level,
            outcome,
            limit,
        }
    }
}

/// The functions of the autonomy decision core.
#[derive(Debug, Clone, Copy)]
pub struct Autonomy;

impl Autonomy {
    /// How long a grant of `level` lasts when the person names no expiry, in
    /// milliseconds: 24 hours for `full`, 7 days for `trusted`, and no
    /// expiry for the other levels (spec section 227, group 10).
    #[must_use]
    pub const fn default_lifetime_millis(level: AutonomyLevel) -> Option<i64> {
        const HOUR: i64 = 60 * 60 * 1_000;
        match level {
            AutonomyLevel::Full => Some(24 * HOUR),
            AutonomyLevel::Trusted => Some(7 * 24 * HOUR),
            AutonomyLevel::ReadOnly | AutonomyLevel::Ask | AutonomyLevel::DryRun => None,
        }
    }

    /// The level in force for `call` at `now`.
    ///
    /// Of the grants in force at `now` whose scope covers the call, the one
    /// of the narrowest [`ScopeKind`] wins; between grants of the same kind,
    /// the lowest level wins, and between grants of the same level the
    /// earliest granted. With none, the level is `ask`. An expired grant,
    /// and one granted after `now`, do not count.
    ///
    /// # Errors
    ///
    /// `policy`/`autonomy_record_filter_not_built` when any grant that
    /// counts for the call names a record filter: such a grant cannot be
    /// weighed, and the call is refused rather than decided without it.
    pub fn resolve(
        grants: &[AutonomyGrant],
        call: &AutonomyCall,
        now: Timestamp,
    ) -> Result<EffectiveLevel, Failure> {
        let counting: Vec<&AutonomyGrant> = grants
            .iter()
            .filter(|grant| grant.in_force_at(now) && grant.scope.covers(call))
            .collect();
        if counting.iter().any(|grant| grant.record_filter.is_some()) {
            return Err(failure::autonomy_record_filter_not_built());
        }
        let Some(narrowest) = counting.iter().map(|grant| grant.scope.kind()).min() else {
            return Ok(EffectiveLevel::ask());
        };
        let tied: Vec<&&AutonomyGrant> = counting
            .iter()
            .filter(|grant| grant.scope.kind() == narrowest)
            .collect();
        let winner = tied
            .iter()
            .min_by_key(|grant| (grant.level.rank(), grant.granted_at, grant.id));
        Ok(
            winner.map_or_else(EffectiveLevel::ask, |grant| EffectiveLevel {
                level: grant.level,
                grant: Some(grant.id),
                scope: narrowest,
                reason: if tied.len() > 1 {
                    Resolution::LowerOfATie
                } else {
                    Resolution::Narrowest
                },
            }),
        )
    }

    /// What `level` makes of a call of `effect` and `hazard`, or of a
    /// publish when `publish` is set.
    ///
    /// | Level | A read | A write | A publish |
    /// | --- | --- | --- | --- |
    /// | `read-only` | runs | refused | refused |
    /// | `ask` | runs | asks | asks |
    /// | `trusted` | runs | runs when its effect class is not `irreversible` and its hazard is `none`; asks otherwise | asks |
    /// | `full` | runs | runs | runs |
    /// | `dry-run` | runs | previewed | previewed |
    ///
    /// A read is not affected by the level: `dry-run` and `read-only` still
    /// run it, since a read sends nothing that writes. `Run` here never
    /// means more than "no person's approval is needed": the policy engine
    /// still applies its guardrails, and an irreversible write or one with
    /// a hazard still waits for a person under `full`
    /// ([`crate::Policy::decide_with`]).
    #[must_use]
    pub fn outcome(
        level: AutonomyLevel,
        effect: EffectClass,
        hazard: Hazard,
        publish: bool,
    ) -> AutonomyOutcome {
        if !publish && effect == EffectClass::Read {
            return AutonomyOutcome::Run;
        }
        match level {
            AutonomyLevel::ReadOnly => AutonomyOutcome::Refuse,
            AutonomyLevel::DryRun => AutonomyOutcome::Preview,
            AutonomyLevel::Ask => AutonomyOutcome::Ask,
            AutonomyLevel::Trusted
                if !publish && effect != EffectClass::Irreversible && hazard == Hazard::None =>
            {
                AutonomyOutcome::Run
            }
            AutonomyLevel::Trusted => AutonomyOutcome::Ask,
            AutonomyLevel::Full => AutonomyOutcome::Run,
        }
    }

    /// The outcome once the limits are counted. Only a write (not a read,
    /// and not a publish) that would run without a person is counted; at a
    /// limit it asks, or is refused when `at_limit` is `stop`. Returns the
    /// outcome and the limit that changed it.
    #[must_use]
    pub fn limit(
        outcome: AutonomyOutcome,
        effect: EffectClass,
        publish: bool,
        counts: &WriteCounts,
        limits: &AutonomyLimits,
    ) -> (AutonomyOutcome, Option<LimitName>) {
        if outcome != AutonomyOutcome::Run || publish || effect == EffectClass::Read {
            return (outcome, None);
        }
        match counts.reached(limits) {
            None => (outcome, None),
            Some(limit) => match limits.at_limit {
                AtLimit::Stop => (AutonomyOutcome::Refuse, Some(limit)),
                AtLimit::Ask | AtLimit::DropToAsk => (AutonomyOutcome::Ask, Some(limit)),
            },
        }
    }

    /// The failure a call refused by `step` is told, for a step whose
    /// outcome is `Refuse` or `Preview`.
    #[must_use]
    pub fn refusal(step: &AutonomyStep) -> Option<Failure> {
        match (step.outcome, step.limit) {
            (AutonomyOutcome::Refuse, Some(limit)) => {
                Some(failure::autonomy_limit_reached(limit.as_str()))
            }
            (AutonomyOutcome::Refuse, None) => Some(failure::autonomy_read_only()),
            (AutonomyOutcome::Preview, _) => Some(failure::autonomy_dry_run()),
            (AutonomyOutcome::Ask | AutonomyOutcome::Run, _) => None,
        }
    }
}

/// The rules an autonomy step records, with what each says, for `explain`.
pub(crate) const AUTONOMY_RULES: &[(&str, &str)] = &[
    (
        "autonomy.read_only",
        "The autonomy level a person set for this call is `read-only`: no write runs, even with approval.",
    ),
    (
        "autonomy.dry_run",
        "The autonomy level a person set for this call is `dry-run`: the write was planned and previewed, and nothing was sent.",
    ),
    (
        "autonomy.trusted",
        "The autonomy level a person set for this call is `trusted`, so this reversible write without a hazard needs no person's approval.",
    ),
    (
        "autonomy.full",
        "The autonomy level a person set for this call is `full`, so this write needs no person's approval.",
    ),
    (
        "autonomy.limit.writes_per_run",
        "The limit on writes without approval in one run is reached.",
    ),
    (
        "autonomy.limit.writes_per_hour",
        "The limit on writes without approval in one hour is reached.",
    ),
    (
        "autonomy.limit.writes_per_day",
        "The limit on writes without approval in one day is reached.",
    ),
    (
        "autonomy.limit.records_per_pipeline",
        "The limit on records one pipeline run writes without approval is reached.",
    ),
];

#[cfg(test)]
mod tests {
    use a2m_core::{
        AutonomyLevel, EffectClass, Environment, GrantId, Hazard, OperationName, PrincipalId,
        TargetName, Timestamp,
    };

    use super::{
        AUTONOMY_RULES, AtLimit, Autonomy, AutonomyCall, AutonomyFact, AutonomyGrant,
        AutonomyLimits, AutonomyOutcome, AutonomyScope, AutonomyStep, EffectiveLevel, GrantSource,
        LimitName, Resolution, ScopeKind, WriteCounts,
    };
    use crate::failure::AUTONOMY_RECORD_FILTER_NOT_BUILT;
    use crate::model::{ConnectionName, ProjectName, ToolsetName};

    const NOW: i64 = 1_800_000_000_000;
    const HOUR: i64 = 60 * 60 * 1_000;

    fn at(millis: i64) -> Timestamp {
        Timestamp::from_unix_millis(millis)
    }

    fn grant(number: u8, level: AutonomyLevel, scope: AutonomyScope) -> AutonomyGrant {
        AutonomyGrant {
            id: GrantId::from_bytes([number; 16]),
            level,
            scope,
            record_filter: None,
            expires_at: Some(at(NOW + HOUR)),
            granted_by: PrincipalId::from_bytes([1; 16]),
            granted_at: at(NOW - HOUR),
            source: GrantSource::Presence,
        }
    }

    fn production() -> AutonomyScope {
        AutonomyScope::Environment(Environment::new("production").unwrap())
    }

    fn call_in(environment: &str) -> AutonomyCall {
        AutonomyCall {
            project: Some(ProjectName::new("shop").unwrap()),
            target: Some(TargetName::new("example").unwrap()),
            environment: Some(Environment::new(environment).unwrap()),
            toolset: Some(ToolsetName::new("build").unwrap()),
            operation: Some(OperationName::new("example_orders_order_update").unwrap()),
            connection: Some(ConnectionName::new("c1").unwrap()),
        }
    }

    #[test]
    fn each_level_against_each_effect_class_hazard_and_publish() {
        use AutonomyLevel::{Ask, DryRun, Full, ReadOnly, Trusted};
        use AutonomyOutcome as O;
        use EffectClass::{Irreversible, Read, Write};
        // (level, effect, hazard, publish) -> outcome, for every hazard of a
        // case where the hazard matters, and `none` otherwise.
        for hazard in Hazard::ALL.iter().copied() {
            let hazardous = hazard != Hazard::None;
            let table = [
                // A read is not affected by the level.
                (ReadOnly, Read, false, O::Run),
                (Ask, Read, false, O::Run),
                (Trusted, Read, false, O::Run),
                (Full, Read, false, O::Run),
                (DryRun, Read, false, O::Run),
                (ReadOnly, Write, false, O::Refuse),
                (ReadOnly, Irreversible, false, O::Refuse),
                (ReadOnly, Write, true, O::Refuse),
                (Ask, Write, false, O::Ask),
                (Ask, Irreversible, false, O::Ask),
                (Ask, Write, true, O::Ask),
                (
                    Trusted,
                    Write,
                    false,
                    if hazardous { O::Ask } else { O::Run },
                ),
                (Trusted, Irreversible, false, O::Ask),
                (Trusted, Write, true, O::Ask),
                (Trusted, Read, true, O::Ask),
                (Full, Write, false, O::Run),
                (Full, Irreversible, false, O::Run),
                (Full, Write, true, O::Run),
                (DryRun, Write, false, O::Preview),
                (DryRun, Irreversible, false, O::Preview),
                (DryRun, Write, true, O::Preview),
            ];
            for (level, effect, publish, expected) in table {
                assert_eq!(
                    Autonomy::outcome(level, effect, hazard, publish),
                    expected,
                    "{level} {effect} {hazard} publish={publish}"
                );
            }
        }
    }

    #[test]
    fn with_no_grant_the_level_is_ask() {
        let resolved = Autonomy::resolve(&[], &call_in("test"), at(NOW)).unwrap();
        assert_eq!(resolved, EffectiveLevel::ask());
        assert_eq!(resolved.level, AutonomyLevel::Ask);
        assert_eq!(resolved.reason, Resolution::NoGrant);
        // A grant that covers something else counts for nothing.
        let other = grant(
            1,
            AutonomyLevel::Full,
            AutonomyScope::Target(TargetName::new("other").unwrap()),
        );
        let resolved = Autonomy::resolve(&[other], &call_in("test"), at(NOW)).unwrap();
        assert_eq!(resolved, EffectiveLevel::ask());
    }

    #[test]
    fn the_narrowest_grant_wins() {
        let call = call_in("test");
        let scopes = [
            (AutonomyScope::Default, ScopeKind::Default),
            (
                AutonomyScope::Project(ProjectName::new("shop").unwrap()),
                ScopeKind::Project,
            ),
            (
                AutonomyScope::Connection(ConnectionName::new("c1").unwrap()),
                ScopeKind::Connection,
            ),
            (
                AutonomyScope::Toolset(ToolsetName::new("build").unwrap()),
                ScopeKind::Toolset,
            ),
            (
                AutonomyScope::Target(TargetName::new("example").unwrap()),
                ScopeKind::Target,
            ),
            (
                AutonomyScope::Environment(Environment::new("test").unwrap()),
                ScopeKind::Environment,
            ),
            (
                AutonomyScope::Operation(
                    OperationName::new("example_orders_order_update").unwrap(),
                ),
                ScopeKind::Operation,
            ),
        ];
        // Each scope added in turn, from the widest, is narrower than the
        // ones before, so it wins whatever their levels; the levels
        // alternate so that a tie rule could not explain the result.
        let mut grants = Vec::new();
        for (index, (scope, kind)) in scopes.into_iter().enumerate() {
            let level = if index % 2 == 0 {
                AutonomyLevel::Full
            } else {
                AutonomyLevel::ReadOnly
            };
            let number = u8::try_from(index + 1).unwrap();
            grants.push(grant(number, level, scope));
            let resolved = Autonomy::resolve(&grants, &call, at(NOW)).unwrap();
            assert_eq!(resolved.scope, kind);
            assert_eq!(resolved.level, level, "{kind}");
            assert_eq!(resolved.grant, Some(GrantId::from_bytes([number; 16])));
            assert_eq!(resolved.reason, Resolution::Narrowest);
        }
        // The declared order of the kinds is the order of narrowness.
        assert_eq!(
            ScopeKind::ALL,
            &[
                ScopeKind::Operation,
                ScopeKind::Environment,
                ScopeKind::Target,
                ScopeKind::Toolset,
                ScopeKind::Connection,
                ScopeKind::Project,
                ScopeKind::Default,
            ]
        );
    }

    #[test]
    fn a_tie_goes_to_the_lower_level() {
        let call = call_in("test");
        let grants = [
            grant(1, AutonomyLevel::Full, AutonomyScope::Default),
            grant(2, AutonomyLevel::Trusted, AutonomyScope::Default),
            grant(3, AutonomyLevel::DryRun, AutonomyScope::Default),
            grant(4, AutonomyLevel::Ask, AutonomyScope::Default),
        ];
        let resolved = Autonomy::resolve(&grants, &call, at(NOW)).unwrap();
        assert_eq!(resolved.level, AutonomyLevel::DryRun);
        assert_eq!(resolved.grant, Some(GrantId::from_bytes([3; 16])));
        assert_eq!(resolved.reason, Resolution::LowerOfATie);
        let with_read_only = [
            grants[0].clone(),
            grant(5, AutonomyLevel::ReadOnly, AutonomyScope::Default),
            grants[2].clone(),
        ];
        let resolved = Autonomy::resolve(&with_read_only, &call, at(NOW)).unwrap();
        assert_eq!(resolved.level, AutonomyLevel::ReadOnly);
        // In any order of the grants, the same one wins.
        let mut reversed = grants.to_vec();
        reversed.reverse();
        assert_eq!(
            Autonomy::resolve(&reversed, &call, at(NOW)).unwrap().grant,
            Some(GrantId::from_bytes([3; 16]))
        );
    }

    #[test]
    fn full_by_default_and_ask_for_production() {
        let grants = [
            grant(1, AutonomyLevel::Full, AutonomyScope::Default),
            grant(2, AutonomyLevel::Ask, production()),
        ];
        let write = |environment: &str| {
            let effective = Autonomy::resolve(&grants, &call_in(environment), at(NOW)).unwrap();
            Autonomy::outcome(effective.level, EffectClass::Write, Hazard::None, false)
        };
        assert_eq!(write("production"), AutonomyOutcome::Ask);
        assert_eq!(write("test"), AutonomyOutcome::Run);
        assert_eq!(write("staging"), AutonomyOutcome::Run);
        // A grant for the whole target does not reach into production.
        let grants = [
            grant(
                1,
                AutonomyLevel::Full,
                AutonomyScope::Target(TargetName::new("example").unwrap()),
            ),
            grant(2, AutonomyLevel::Ask, production()),
        ];
        let effective = Autonomy::resolve(&grants, &call_in("production"), at(NOW)).unwrap();
        assert_eq!(effective.level, AutonomyLevel::Ask);
    }

    #[test]
    fn an_expired_grant_is_ignored() {
        let mut full = grant(1, AutonomyLevel::Full, AutonomyScope::Default);
        full.expires_at = Some(at(NOW));
        let call = call_in("test");
        let just_before = Autonomy::resolve(&[full.clone()], &call, at(NOW - 1)).unwrap();
        assert_eq!(just_before.level, AutonomyLevel::Full);
        let at_expiry = Autonomy::resolve(&[full.clone()], &call, at(NOW)).unwrap();
        assert_eq!(at_expiry, EffectiveLevel::ask());
        // An expired narrower grant leaves the wider one in force.
        let mut narrow = grant(2, AutonomyLevel::ReadOnly, production());
        narrow.expires_at = Some(at(NOW - 1));
        full.expires_at = None;
        let resolved = Autonomy::resolve(&[full, narrow], &call_in("production"), at(NOW)).unwrap();
        assert_eq!(resolved.level, AutonomyLevel::Full);
        // A grant made after the moment asked about does not count yet.
        let mut later = grant(3, AutonomyLevel::Full, AutonomyScope::Default);
        later.granted_at = at(NOW + 1);
        assert_eq!(
            Autonomy::resolve(&[later], &call, at(NOW)).unwrap(),
            EffectiveLevel::ask()
        );
    }

    #[test]
    fn a_grant_with_a_record_filter_is_refused_by_name() {
        let mut filtered = grant(1, AutonomyLevel::Full, AutonomyScope::Default);
        filtered.record_filter = Some("record.status == 'draft'".to_owned());
        let refused = Autonomy::resolve(&[filtered.clone()], &call_in("test"), at(NOW));
        assert_eq!(
            refused.unwrap_err().code(),
            &AUTONOMY_RECORD_FILTER_NOT_BUILT
        );
        assert_eq!(
            filtered.check().unwrap_err().code(),
            &AUTONOMY_RECORD_FILTER_NOT_BUILT
        );
        // One that does not cover the call, or is expired, is not weighed.
        filtered.scope = production();
        assert!(Autonomy::resolve(&[filtered], &call_in("test"), at(NOW)).is_ok());
    }

    #[test]
    fn an_elevated_grant_must_expire() {
        let mut full = grant(1, AutonomyLevel::Full, AutonomyScope::Default);
        assert!(full.check().is_ok());
        full.expires_at = None;
        let expected = a2m_core::FailureCode::SCHEMA_INVALID;
        assert_eq!(full.check().unwrap_err().code(), &expected);
        let mut ask = grant(2, AutonomyLevel::Ask, production());
        ask.expires_at = None;
        assert!(ask.check().is_ok());
        ask.expires_at = Some(ask.granted_at);
        assert_eq!(ask.check().unwrap_err().code(), &expected);
        assert_eq!(
            Autonomy::default_lifetime_millis(AutonomyLevel::Full),
            Some(24 * HOUR)
        );
        assert_eq!(
            Autonomy::default_lifetime_millis(AutonomyLevel::Trusted),
            Some(7 * 24 * HOUR)
        );
        assert_eq!(Autonomy::default_lifetime_millis(AutonomyLevel::Ask), None);
    }

    #[test]
    fn a_limit_drops_to_ask_or_stops() {
        let limits = AutonomyLimits::default();
        assert_eq!(
            (
                limits.writes_per_run,
                limits.writes_per_hour,
                limits.writes_per_day,
                limits.records_per_pipeline,
                limits.at_limit
            ),
            (100, 500, 2_000, 100, AtLimit::DropToAsk)
        );
        let run = AutonomyOutcome::Run;
        let write = EffectClass::Write;
        let under = WriteCounts {
            this_run: 99,
            this_hour: 499,
            this_day: 1_999,
            pipeline_records: Some(100),
        };
        assert_eq!(
            Autonomy::limit(run, write, false, &under, &limits),
            (run, None)
        );
        let cases = [
            (
                WriteCounts {
                    this_run: 100,
                    ..under
                },
                LimitName::WritesPerRun,
            ),
            (
                WriteCounts {
                    this_hour: 500,
                    ..under
                },
                LimitName::WritesPerHour,
            ),
            (
                WriteCounts {
                    this_day: 2_000,
                    ..under
                },
                LimitName::WritesPerDay,
            ),
            (
                WriteCounts {
                    pipeline_records: Some(101),
                    ..under
                },
                LimitName::RecordsPerPipeline,
            ),
        ];
        let stop = AutonomyLimits {
            at_limit: AtLimit::Stop,
            ..limits
        };
        for (counts, limit) in cases {
            assert_eq!(
                Autonomy::limit(run, write, false, &counts, &limits),
                (AutonomyOutcome::Ask, Some(limit))
            );
            assert_eq!(
                Autonomy::limit(run, write, false, &counts, &stop),
                (AutonomyOutcome::Refuse, Some(limit))
            );
            // Only a write that would run without a person is counted.
            assert_eq!(
                Autonomy::limit(AutonomyOutcome::Ask, write, false, &counts, &stop),
                (AutonomyOutcome::Ask, None)
            );
            assert_eq!(
                Autonomy::limit(run, EffectClass::Read, false, &counts, &stop),
                (run, None)
            );
            assert_eq!(
                Autonomy::limit(run, write, true, &counts, &stop),
                (run, None)
            );
        }
        // Through a fact: `full` at the limit asks.
        let fact = AutonomyFact {
            effective: EffectiveLevel {
                level: AutonomyLevel::Full,
                ..EffectiveLevel::ask()
            },
            limits,
            counts: WriteCounts {
                this_day: 2_000,
                ..WriteCounts::default()
            },
        };
        let step = fact.step(write, Hazard::None, false);
        assert_eq!(step.outcome, AutonomyOutcome::Ask);
        assert_eq!(step.rule(), "autonomy.limit.writes_per_day");
    }

    #[test]
    fn every_rule_a_step_records_is_described() {
        let mut steps = Vec::new();
        for level in AutonomyLevel::ALL.iter().copied() {
            steps.push(AutonomyStep {
                level,
                outcome: AutonomyOutcome::Run,
                limit: None,
            });
        }
        for limit in LimitName::ALL.iter().copied() {
            steps.push(AutonomyStep {
                level: AutonomyLevel::Full,
                outcome: AutonomyOutcome::Ask,
                limit: Some(limit),
            });
        }
        for step in steps {
            let rule = step.rule();
            // `ask` changes no decision, so it records no rule.
            if step.level == AutonomyLevel::Ask && step.limit.is_none() {
                continue;
            }
            assert!(
                AUTONOMY_RULES.iter().any(|(id, _)| *id == rule),
                "{rule} is not described"
            );
            assert!(crate::model::RuleId::new(&rule).is_ok(), "{rule}");
        }
    }

    #[test]
    fn a_grant_and_its_scope_are_written_by_name() {
        let stored = grant(1, AutonomyLevel::DryRun, production());
        let text = serde_json::to_value(&stored).unwrap();
        assert_eq!(text["level"], "dry-run");
        assert_eq!(text["scope"]["kind"], "environment");
        assert_eq!(text["scope"]["name"], "production");
        assert_eq!(text["source"], "presence");
        assert!(text.get("record_filter").is_none());
        let back: AutonomyGrant = serde_json::from_value(text).unwrap();
        assert_eq!(back, stored);
        let default = serde_json::to_value(AutonomyScope::Default).unwrap();
        assert_eq!(default["kind"], "default");
    }
}

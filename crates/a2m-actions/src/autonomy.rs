//! Autonomy in the actions (spec section 227, decisions 0505 and 0510): the
//! grants a person made, kept in the store; the grants of the
//! installation's `autonomy.toml`, read at each start and only from a file
//! no account but an administrator can change; the presets; the counts of
//! writes that ran without a person; and the fact the policy engine weighs.
//!
//! The decision itself is `a2m-policy`'s (`Autonomy`, `Policy::decide_with`).
//! What is here only gathers its facts: nothing here decides whether a call
//! may happen, and nothing here makes a grant. A grant is stored only by
//! `autonomy.grant` carried out from the engine's page by its person
//! (`crate::handlers::autonomy`).

use std::path::PathBuf;

use a2m_core::{
    AutonomyLevel, Digest, Environment, Failure, GrantId, OperationName, PrincipalId, RunId,
    TargetName, Timestamp, WorkspaceId,
};
use a2m_ledger::{Owner, SqlValue, Tx};
use a2m_policy::{
    AtLimit, Autonomy, AutonomyCall, AutonomyFact, AutonomyGrant, AutonomyLimits, AutonomyScope,
    ConnectionName, GrantSource, ProjectName, ToolsetName, WriteCounts,
};

use crate::codes;
use crate::settings::Settings;

/// The installation's file of grants, in the installation's settings
/// folder beside `settings.toml`.
pub const AUTONOMY_FILE_NAME: &str = "autonomy.toml";

/// The longest a person may make a grant last, in minutes: thirty days.
pub(crate) const LONGEST_MINUTES: i64 = 30 * 24 * 60;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// One autonomy preset of section 227, group 14: a named set of grants,
/// each a level at a scope, shown in full before it is granted.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    /// Its name.
    pub name: &'static str,
    /// What it sets, in a sentence.
    pub about: &'static str,
    /// Its grants, each a level and a scope written as
    /// [`scope_of`] reads one.
    pub grants: &'static [(AutonomyLevel, &'static str)],
}

/// The six presets of section 227, as data.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "locked-down",
        about: "`read-only` everywhere: no write runs, even with approval.",
        grants: &[(AutonomyLevel::ReadOnly, "default")],
    },
    Preset {
        name: "supervised",
        about: "`ask` everywhere: every write and every publish waits for a person. The default.",
        grants: &[(AutonomyLevel::Ask, "default")],
    },
    Preset {
        name: "trusted-helper",
        about: "`trusted` by default, and `ask` for the environment `production`.",
        grants: &[
            (AutonomyLevel::Trusted, "default"),
            (AutonomyLevel::Ask, "environment:production"),
        ],
    },
    Preset {
        name: "full-autonomy",
        about: "`full` by default for 24 hours, and `ask` for the environment `production`.",
        grants: &[
            (AutonomyLevel::Full, "default"),
            (AutonomyLevel::Ask, "environment:production"),
        ],
    },
    Preset {
        name: "ci-headless",
        about: "`trusted` in the environment `test`, and `ask` elsewhere: meant for the installation's `autonomy.toml` of a headless run.",
        grants: &[
            (AutonomyLevel::Trusted, "environment:test"),
            (AutonomyLevel::Ask, "default"),
        ],
    },
    Preset {
        name: "read-only-reporting",
        about: "`read-only` everywhere, with every read allowed: a read runs at every level.",
        grants: &[(AutonomyLevel::ReadOnly, "default")],
    },
];

/// The names of the presets, for an input's closed list of words.
pub(crate) const PRESET_NAMES: &[&str] = &[
    "locked-down",
    "supervised",
    "trusted-helper",
    "full-autonomy",
    "ci-headless",
    "read-only-reporting",
];

/// The preset of that name.
#[must_use]
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.name == name)
}

/// The levels, as an input's closed list of words.
pub(crate) const LEVEL_WORDS: &[&str] = &["read-only", "ask", "trusted", "full", "dry-run"];

fn bad_scope(text: &str) -> Failure {
    codes::input(
        codes::SCHEMA_INVALID,
        format!("`{}` is not a scope of a grant.", codes::shown(text)),
        "Write `default`, or a scope kind and a name joined by `:`: `project:<name>`, `target:<name>`, `environment:<name>`, `toolset:<name>`, `operation:<tool>`, or `caller_connection:<name>`.",
    )
}

/// The scope a text names: `default`, or a scope kind of section 227 and a
/// name joined by `:`, as `environment:production`.
///
/// # Errors
///
/// `input`/`schema_invalid` for any other text, or a name that is not well
/// formed for its kind.
pub fn scope_of(text: &str) -> Result<AutonomyScope, Failure> {
    if text == "default" {
        return Ok(AutonomyScope::Default);
    }
    let Some((kind, name)) = text.split_once(':') else {
        return Err(bad_scope(text));
    };
    let wrong = |_| bad_scope(text);
    Ok(match kind {
        "project" => AutonomyScope::Project(ProjectName::new(name).map_err(wrong)?),
        "target" => AutonomyScope::Target(TargetName::new(name).map_err(|_| bad_scope(text))?),
        "environment" => {
            AutonomyScope::Environment(Environment::new(name).map_err(|_| bad_scope(text))?)
        }
        "toolset" => AutonomyScope::Toolset(ToolsetName::new(name).map_err(wrong)?),
        "operation" => {
            AutonomyScope::Operation(OperationName::new(name).map_err(|_| bad_scope(text))?)
        }
        "caller_connection" => AutonomyScope::Connection(ConnectionName::new(name).map_err(wrong)?),
        _ => return Err(bad_scope(text)),
    })
}

/// A scope written as [`scope_of`] reads it.
#[must_use]
pub fn scope_text(scope: &AutonomyScope) -> String {
    match scope {
        AutonomyScope::Default => "default".to_owned(),
        AutonomyScope::Project(name) => format!("project:{}", name.as_str()),
        AutonomyScope::Target(name) => format!("target:{name}"),
        AutonomyScope::Environment(name) => format!("environment:{name}"),
        AutonomyScope::Toolset(name) => format!("toolset:{}", name.as_str()),
        AutonomyScope::Operation(name) => format!("operation:{name}"),
        AutonomyScope::Connection(name) => format!("caller_connection:{}", name.as_str()),
    }
}

/// The scope in words, for a page.
#[must_use]
pub fn scope_words(scope: &AutonomyScope) -> String {
    match scope {
        AutonomyScope::Default => "every call".to_owned(),
        AutonomyScope::Project(name) => format!("the calls of the project `{}`", name.as_str()),
        AutonomyScope::Target(name) => format!("the calls of the target `{name}`"),
        AutonomyScope::Environment(name) => format!("the calls in the environment `{name}`"),
        AutonomyScope::Toolset(name) => {
            format!("the calls through the toolset `{}`", name.as_str())
        }
        AutonomyScope::Operation(name) => format!("the calls of the tool `{name}`"),
        AutonomyScope::Connection(name) => {
            format!("the calls over the caller connection `{}`", name.as_str())
        }
    }
}

/// The name a project folder has as the scope of a grant: its last part,
/// in lowercase, with every character a project name may not hold put in
/// place of by `_`. `None` when what is left is not a project name.
#[must_use]
pub fn project_name(folder: &std::path::Path) -> Option<ProjectName> {
    let last = folder.file_name()?.to_str()?;
    let name: String = last
        .chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    ProjectName::new(&name).ok()
}

/// One grant a person or the file asks to be made: a level at a scope, for
/// a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) level: AutonomyLevel,
    pub(crate) scope: AutonomyScope,
    /// How long it lasts from the moment it is made, in milliseconds;
    /// `None` for no expiry, which only a level that raises nothing may
    /// have.
    pub(crate) lasts_ms: Option<i64>,
    /// The preset it comes from, if one.
    pub(crate) preset: Option<&'static str>,
}

/// The grants an input of `autonomy.grant` or `autonomy.request` asks for:
/// one level at one scope, or every grant of one preset. `lasts_minutes`
/// is the person's own choice of how long each elevated grant lasts; with
/// none, each lasts its level's default.
///
/// # Errors
///
/// `input`/`schema_invalid` when both a preset and a level are named, or
/// neither; for a scope that is not one; for a time outside 1 minute to 30
/// days.
pub(crate) fn asked(
    level: Option<&str>,
    scope: Option<&str>,
    preset_name: Option<&str>,
    lasts_minutes: Option<i64>,
) -> Result<Vec<Asked>, Failure> {
    if let Some(minutes) = lasts_minutes
        && !(1..=LONGEST_MINUTES).contains(&minutes)
    {
        return Err(codes::input(
            codes::SCHEMA_INVALID,
            "A grant lasts from 1 minute to 30 days.",
            "Give `expires_in_minutes` from 1 to 43200, or leave it out for the level's default: 24 hours for `full`, 7 days for `trusted`.",
        ));
    }
    let lasts = |level: AutonomyLevel| match lasts_minutes {
        Some(minutes) => Some(minutes.saturating_mul(MINUTE)),
        None => Autonomy::default_lifetime_millis(level),
    };
    match (preset_name, level) {
        (Some(name), None) => {
            if scope.is_some() {
                return Err(codes::input(
                    codes::SCHEMA_INVALID,
                    "A preset names its own scopes, so `scope` is not given with `preset`.",
                    "Leave out `scope`, or name a `level` and a `scope` in place of the preset.",
                ));
            }
            let found = preset(name).ok_or_else(|| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    format!("`{}` is not a preset.", codes::shown(name)),
                    format!("Name one of: {}.", PRESET_NAMES.join(", ")),
                )
            })?;
            found
                .grants
                .iter()
                .map(|(level, scope)| {
                    Ok(Asked {
                        level: *level,
                        scope: scope_of(scope)?,
                        lasts_ms: lasts(*level),
                        preset: Some(found.name),
                    })
                })
                .collect()
        }
        (None, Some(word)) => {
            let level: AutonomyLevel = word.parse().map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    format!("`{}` is not an autonomy level.", codes::shown(word)),
                    format!("Name one of: {}.", LEVEL_WORDS.join(", ")),
                )
            })?;
            Ok(vec![Asked {
                level,
                scope: scope_of(scope.unwrap_or("default"))?,
                lasts_ms: lasts(level),
                preset: None,
            }])
        }
        _ => Err(codes::input(
            codes::SCHEMA_INVALID,
            "A grant names either a `level` (with a `scope`) or a `preset`, and not both.",
            "Give `level` and `scope`, such as `full` and `default`, or `preset`, such as `trusted-helper`.",
        )),
    }
}

/// The highest level among the grants asked for.
pub(crate) fn highest(asked: &[Asked]) -> AutonomyLevel {
    asked
        .iter()
        .map(|grant| grant.level)
        .max_by_key(|level| level.rank())
        .unwrap_or(AutonomyLevel::Ask)
}

/// A length of time in words, for a page.
pub(crate) fn lasting(ms: i64) -> String {
    if ms % DAY == 0 && ms >= 2 * DAY {
        let days = ms / DAY;
        format!("{days} {}", if days == 1 { "day" } else { "days" })
    } else if ms % HOUR == 0 {
        let hours = ms / HOUR;
        format!("{hours} {}", if hours == 1 { "hour" } else { "hours" })
    } else {
        let minutes = ms / MINUTE;
        format!(
            "{minutes} {}",
            if minutes == 1 { "minute" } else { "minutes" }
        )
    }
}

/// The line a page shows for one grant asked for.
pub(crate) fn asked_line(grant: &Asked) -> String {
    let time = grant.lasts_ms.map_or_else(
        || "with no expiry".to_owned(),
        |ms| format!("for {} from your press", lasting(ms)),
    );
    format!(
        "Grant `{}` for {} (scope `{}`), {time}.",
        grant.level,
        scope_words(&grant.scope),
        scope_text(&grant.scope)
    )
}

/// What the level allows, in a sentence, for a page.
pub(crate) fn level_words(level: AutonomyLevel) -> &'static str {
    match level {
        AutonomyLevel::ReadOnly => "no write runs, even with approval",
        AutonomyLevel::Ask => "every write and every publish waits for you, as by default",
        AutonomyLevel::Trusted => {
            "a reversible write without a hazard runs without asking you; an irreversible write, a write with a hazard, and a publish still ask"
        }
        AutonomyLevel::Full => {
            "writes and publishes run without asking you; an irreversible write and a write with a hazard still ask, and the kill switch, the read-back of every write, and the audit log stay on"
        }
        AutonomyLevel::DryRun => {
            "every write is planned and previewed, and nothing that writes is sent"
        }
    }
}

// The store.

fn level_of(text: &str) -> Option<AutonomyLevel> {
    text.parse().ok()
}

fn scope_from_row(kind: &str, name: &str) -> Option<AutonomyScope> {
    if kind == "default" {
        return name.is_empty().then_some(AutonomyScope::Default);
    }
    scope_of(&format!("{kind}:{name}")).ok()
}

fn scope_parts(scope: &AutonomyScope) -> (&'static str, String) {
    let text = scope_text(scope);
    let kind = scope.kind().as_str();
    let name = text
        .split_once(':')
        .map(|(_, name)| name.to_owned())
        .unwrap_or_default();
    (kind, name)
}

/// One grant as the store holds it: the grant, the preset it came from,
/// and whether and when it was revoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stored {
    pub(crate) grant: AutonomyGrant,
    pub(crate) preset: Option<String>,
    pub(crate) revoked_at: Option<Timestamp>,
}

/// Stores one grant a person made.
pub(crate) fn insert(
    tx: &mut Tx<'_>,
    workspace: WorkspaceId,
    grant: &AutonomyGrant,
    preset: Option<&str>,
) -> Result<(), Failure> {
    let (kind, name) = scope_parts(&grant.scope);
    tx.tables(Owner::Actions).execute(
        "INSERT INTO actions_autonomy_grants
            (grant_id, workspace_id, level, scope_kind, scope_name, record_filter,
             expires_at, granted_by, granted_at, source, preset)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        &[
            SqlValue::from(grant.id.to_string()),
            SqlValue::from(workspace.to_string()),
            SqlValue::from(grant.level.as_str()),
            SqlValue::from(kind),
            SqlValue::from(name),
            grant
                .record_filter
                .clone()
                .map_or(SqlValue::Null, SqlValue::from),
            grant.expires_at.map_or(SqlValue::Null, SqlValue::from),
            SqlValue::from(grant.granted_by.to_string()),
            SqlValue::from(grant.granted_at),
            SqlValue::from(grant.source.as_str()),
            preset.map_or(SqlValue::Null, SqlValue::from),
        ],
    )?;
    Ok(())
}

fn unreadable() -> Failure {
    codes::busy(
        codes::ENGINE_DEGRADED,
        "A stored autonomy grant cannot be read, so no level is weighed from the store.",
        "Call `doctor.run` for the fix.",
    )
}

/// Every grant the store holds for the workspace, revoked ones too, the
/// newest first. A row that cannot be read is a failure, never skipped: a
/// grant that cannot be weighed could be the lower one.
pub(crate) fn stored(tx: &mut Tx<'_>, workspace: WorkspaceId) -> Result<Vec<Stored>, Failure> {
    let rows = tx.tables(Owner::Actions).query(
        "SELECT grant_id, level, scope_kind, scope_name, record_filter, expires_at,
                granted_by, granted_at, source, preset, revoked_at
         FROM actions_autonomy_grants WHERE workspace_id = ?1
         ORDER BY granted_at DESC, grant_id",
        &[SqlValue::from(workspace.to_string())],
    )?;
    let mut found = Vec::with_capacity(rows.len());
    for row in rows {
        let read = || -> Option<Stored> {
            Some(Stored {
                grant: AutonomyGrant {
                    id: row.text(0).ok()?.parse().ok()?,
                    level: level_of(row.text(1).ok()?)?,
                    scope: scope_from_row(row.text(2).ok()?, row.text(3).ok()?)?,
                    record_filter: row.opt_text(4).ok()?.map(str::to_owned),
                    expires_at: row.opt_int(5).ok()?.map(Timestamp::from_unix_millis),
                    granted_by: row.text(6).ok()?.parse().ok()?,
                    granted_at: Timestamp::from_unix_millis(row.int(7).ok()?),
                    source: match row.text(8).ok()? {
                        "presence" => GrantSource::Presence,
                        _ => return None,
                    },
                },
                preset: row.opt_text(9).ok()?.map(str::to_owned),
                revoked_at: row.opt_int(10).ok()?.map(Timestamp::from_unix_millis),
            })
        };
        found.push(read().ok_or_else(unreadable)?);
    }
    Ok(found)
}

/// Revokes one stored grant: from now on it counts for nothing. Answers
/// whether a grant in force was revoked; one revoked already, or not
/// there, is not.
pub(crate) fn revoke(
    tx: &mut Tx<'_>,
    workspace: WorkspaceId,
    grant: GrantId,
    by: PrincipalId,
) -> Result<bool, Failure> {
    let now = tx.now();
    let changed = tx.tables(Owner::Actions).execute(
        "UPDATE actions_autonomy_grants SET revoked_at = ?1, revoked_by = ?2
         WHERE grant_id = ?3 AND workspace_id = ?4 AND revoked_at IS NULL",
        &[
            SqlValue::from(now),
            SqlValue::from(by.to_string()),
            SqlValue::from(grant.to_string()),
            SqlValue::from(workspace.to_string()),
        ],
    )?;
    Ok(changed > 0)
}

/// Counts one write that ran without a person, in the transaction that
/// begins it.
pub(crate) fn count_write(
    tx: &mut Tx<'_>,
    workspace: WorkspaceId,
    run: RunId,
    records: u32,
) -> Result<(), Failure> {
    let now = tx.now();
    tx.tables(Owner::Actions).execute(
        "INSERT INTO actions_autonomy_writes (run_id, workspace_id, cleared_at, records)
         VALUES (?1, ?2, ?3, ?4) ON CONFLICT (run_id) DO NOTHING",
        &[
            SqlValue::from(run.to_string()),
            SqlValue::from(workspace.to_string()),
            SqlValue::from(now),
            SqlValue::from(records),
        ],
    )?;
    Ok(())
}

fn count_since(tx: &mut Tx<'_>, workspace: WorkspaceId, since: i64) -> Result<u32, Failure> {
    let row = tx.tables(Owner::Actions).query_first(
        "SELECT COUNT(*) FROM actions_autonomy_writes
         WHERE workspace_id = ?1 AND cleared_at >= ?2",
        &[SqlValue::from(workspace.to_string()), SqlValue::from(since)],
    )?;
    let count = row.map_or(Ok(0), |row| row.int(0))?;
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

// The installation's file.

/// What the engine took from the installation's `autonomy.toml` at its
/// start: the grants, or why none was taken.
#[derive(Debug, Clone, Default)]
pub struct Installed {
    /// The file's path, when there is one.
    pub path: Option<PathBuf>,
    /// The grants it makes, each of source `installation_file`.
    pub grants: Vec<AutonomyGrant>,
    /// The preset each grant came from, by index, if one.
    pub presets: Vec<Option<&'static str>>,
    /// Why the file grants nothing, when it was refused.
    pub refused: Option<Failure>,
    /// Whether the engine runs as the administrator: `None` where this
    /// build cannot tell.
    pub as_administrator: Option<bool>,
}

fn file_refused(path: &std::path::Path, why: &str) -> Failure {
    codes::policy(
        codes::AUTONOMY_FILE_REFUSED,
        format!(
            "The installation's `{}` grants nothing: {why}.",
            path.display()
        ),
        "An installation's grant is taken only from a file no account but an administrator can change; a person makes a grant on the engine's page instead, with `anything2mcp autonomy grant`.",
    )
}

fn file_invalid(path: &std::path::Path, why: &str) -> Failure {
    codes::policy(
        codes::AUTONOMY_FILE_REFUSED,
        format!(
            "The installation's `{}` grants nothing: {why}.",
            path.display()
        ),
        "Write each grant as `[[grant]]` with `level` and at most one scope key (`project`, `target`, `environment`, `toolset`, `operation`, `caller_connection`) and an optional `lasts_minutes`, or with `preset` alone.",
    )
}

impl Installed {
    /// What the file of `settings` makes, read as the engine starts at
    /// `now`. A file another account may change grants nothing and is
    /// refused by name (decision 0241's check); so is one that is not
    /// well formed, whole. Each grant counts from `now` and lasts at most
    /// its level's default lifetime: 24 hours for `full`, 7 days for
    /// `trusted`.
    #[must_use]
    pub fn of(settings: &Settings, granted_by: PrincipalId, now: Timestamp) -> Self {
        let as_administrator = crate::settings::runs_as_administrator();
        let Some(file) = settings.autonomy_file() else {
            return Self {
                as_administrator,
                ..Self::default()
            };
        };
        let mut installed = Self {
            path: Some(file.path.clone()),
            as_administrator,
            ..Self::default()
        };
        if let Some(why) = file.why_not() {
            installed.refused = Some(file_refused(&file.path, &why));
            return installed;
        }
        match parse_file(&file.path, &file.text, granted_by, now) {
            Ok((grants, presets)) => {
                installed.grants = grants;
                installed.presets = presets;
            }
            Err(failure) => installed.refused = Some(failure),
        }
        installed
    }
}

const FILE_KEYS: &[&str] = &[
    "level",
    "preset",
    "lasts_minutes",
    "project",
    "target",
    "environment",
    "toolset",
    "operation",
    "caller_connection",
];

type Parsed = (Vec<AutonomyGrant>, Vec<Option<&'static str>>);

fn parse_file(
    path: &std::path::Path,
    text: &str,
    granted_by: PrincipalId,
    now: Timestamp,
) -> Result<Parsed, Failure> {
    let table: toml::Table = text
        .parse()
        .map_err(|_| file_invalid(path, "it is not TOML"))?;
    if let Some(key) = table.keys().find(|key| key.as_str() != "grant") {
        return Err(file_invalid(
            path,
            &format!("`{}` is not a key of the file", codes::shown(key)),
        ));
    }
    let entries = match table.get("grant") {
        None => return Ok((Vec::new(), Vec::new())),
        Some(toml::Value::Array(entries)) => entries,
        Some(_) => return Err(file_invalid(path, "`grant` is not a list of tables")),
    };
    let digest = Digest::of(text.as_bytes());
    let mut grants = Vec::new();
    let mut presets = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let toml::Value::Table(entry) = entry else {
            return Err(file_invalid(
                path,
                &format!("grant {} is not a table", at + 1),
            ));
        };
        if let Some(key) = entry.keys().find(|key| !FILE_KEYS.contains(&key.as_str())) {
            return Err(file_invalid(
                path,
                &format!(
                    "grant {} names `{}`, which is not a key of a grant",
                    at + 1,
                    codes::shown(key)
                ),
            ));
        }
        let text_of = |key: &str| -> Result<Option<&str>, Failure> {
            match entry.get(key) {
                None => Ok(None),
                Some(toml::Value::String(text)) => Ok(Some(text.as_str())),
                Some(_) => Err(file_invalid(
                    path,
                    &format!("`{key}` of grant {} is not text", at + 1),
                )),
            }
        };
        let scopes: Vec<String> = FILE_KEYS[3..]
            .iter()
            .filter_map(|kind| {
                text_of(kind)
                    .ok()
                    .flatten()
                    .map(|name| format!("{kind}:{name}"))
            })
            .collect();
        if scopes.len() > 1 {
            return Err(file_invalid(
                path,
                &format!("grant {} names more than one scope", at + 1),
            ));
        }
        let lasts_minutes = match entry.get("lasts_minutes") {
            None => None,
            Some(toml::Value::Integer(minutes)) => Some(*minutes),
            Some(_) => {
                return Err(file_invalid(
                    path,
                    &format!("`lasts_minutes` of grant {} is not a whole number", at + 1),
                ));
            }
        };
        let asked = asked(
            text_of("level")?,
            scopes.first().map(String::as_str),
            text_of("preset")?,
            lasts_minutes,
        )
        .map_err(|failure| {
            file_invalid(path, &format!("grant {}: {}", at + 1, failure.message()))
        })?;
        for grant in asked {
            // The file may name no grant longer than its level's default
            // lifetime (decision 0505, "What was inferred").
            if let (Some(lasts), Some(most)) = (
                grant.lasts_ms,
                Autonomy::default_lifetime_millis(grant.level),
            ) && lasts > most
            {
                return Err(file_invalid(
                    path,
                    &format!(
                        "grant {} of `{}` lasts longer than {}, the most a grant of the file may",
                        at + 1,
                        grant.level,
                        lasting(most)
                    ),
                ));
            }
            let index = u64::try_from(grants.len()).unwrap_or(u64::MAX);
            let id_digest = Digest::of(
                &[
                    b"autonomy file grant ".as_slice(),
                    digest.as_bytes(),
                    &index.to_le_bytes(),
                    &now.as_unix_millis().to_le_bytes(),
                ]
                .concat(),
            );
            let mut id = [0_u8; 16];
            id.copy_from_slice(&id_digest.as_bytes()[..16]);
            let made = AutonomyGrant {
                id: GrantId::from_bytes(id),
                level: grant.level,
                scope: grant.scope.clone(),
                record_filter: None,
                expires_at: grant
                    .lasts_ms
                    .map(|ms| Timestamp::from_unix_millis(now.as_unix_millis().saturating_add(ms))),
                granted_by,
                granted_at: now,
                source: GrantSource::InstallationFile,
            };
            made.check()
                .map_err(|failure| file_invalid(path, failure.message()))?;
            grants.push(made);
            presets.push(grant.preset);
        }
    }
    Ok((grants, presets))
}

// The fact.

/// What the policy engine is told of the autonomy level of a call, made
/// inside the transaction that decides it.
#[derive(Debug, Clone)]
pub(crate) struct Facts {
    pub(crate) workspace: WorkspaceId,
    /// The grants of the installation's file.
    pub(crate) file: Vec<AutonomyGrant>,
    pub(crate) limits: AutonomyLimits,
    /// When the engine started: the writes of this run of the engine are
    /// those counted since.
    pub(crate) started_at: Timestamp,
}

impl Facts {
    /// Every grant that may count at `now`: those stored and not revoked,
    /// and the file's.
    pub(crate) fn grants(&self, tx: &mut Tx<'_>) -> Result<Vec<AutonomyGrant>, Failure> {
        let mut grants: Vec<AutonomyGrant> = stored(tx, self.workspace)?
            .into_iter()
            .filter(|stored| stored.revoked_at.is_none())
            .map(|stored| stored.grant)
            .collect();
        grants.extend(self.file.iter().cloned());
        Ok(grants)
    }

    /// The counts of writes that ran without a person, before this one.
    pub(crate) fn counts(
        &self,
        tx: &mut Tx<'_>,
        pipeline_records: Option<u32>,
    ) -> Result<WriteCounts, Failure> {
        let now = tx.now().as_unix_millis();
        Ok(WriteCounts {
            this_run: count_since(tx, self.workspace, self.started_at.as_unix_millis())?,
            this_hour: count_since(tx, self.workspace, now.saturating_sub(HOUR) + 1)?,
            this_day: count_since(tx, self.workspace, now.saturating_sub(DAY) + 1)?,
            pipeline_records,
        })
    }

    /// The fact of one call.
    ///
    /// # Errors
    ///
    /// What reading the store answers; `policy`/
    /// `autonomy_record_filter_not_built` when a grant that counts names a
    /// record filter.
    pub(crate) fn fact(
        &self,
        tx: &mut Tx<'_>,
        call: &AutonomyCall,
        pipeline_records: Option<u32>,
    ) -> Result<AutonomyFact, Failure> {
        let grants = self.grants(tx)?;
        let effective = Autonomy::resolve(&grants, call, tx.now())?;
        Ok(AutonomyFact {
            effective,
            limits: self.limits,
            counts: self.counts(tx, pipeline_records)?,
        })
    }
}

/// The limits of section 227, group 3, from the settings.
#[must_use]
pub(crate) fn limits(settings: &Settings) -> AutonomyLimits {
    let defaults = AutonomyLimits::default();
    let count = |key: &str, default: u32| {
        settings
            .int(key)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or(default)
    };
    AutonomyLimits {
        writes_per_run: count("autonomy.limits.writes_per_run", defaults.writes_per_run),
        writes_per_hour: count("autonomy.limits.writes_per_hour", defaults.writes_per_hour),
        writes_per_day: count("autonomy.limits.writes_per_day", defaults.writes_per_day),
        records_per_pipeline: count(
            "autonomy.limits.records_per_pipeline",
            defaults.records_per_pipeline,
        ),
        at_limit: match settings.text("autonomy.limits.at_limit") {
            Some("stop") => AtLimit::Stop,
            Some("ask") => AtLimit::Ask,
            _ => AtLimit::DropToAsk,
        },
    }
}

impl crate::kernel::Kernel {
    /// What the policy engine is told of the autonomy level of calls in
    /// this kernel's workspace: the file's grants, the limits, and when the
    /// engine started.
    ///
    /// # Errors
    ///
    /// `busy`/`engine_degraded` when the store is not open.
    pub(crate) fn autonomy_facts(&self) -> Result<Facts, Failure> {
        Ok(Facts {
            workspace: self.installation()?.workspace,
            file: self.inner.autonomy.grants.clone(),
            limits: limits(self.settings()),
            started_at: self.inner.started_at,
        })
    }

    /// What the level in force makes of a publish of `target` asked for by
    /// `caller` from `project`: at `full` it runs without the person's
    /// press, at `trusted` and below it asks, at `read-only` and `dry-run`
    /// it is refused (spec section 227).
    ///
    /// # Errors
    ///
    /// What reading the store answers; `policy`/
    /// `autonomy_record_filter_not_built` for a grant that cannot be
    /// weighed.
    pub(crate) async fn publish_step(
        &self,
        caller: &crate::dispatch::Caller,
        target: &TargetName,
        project: Option<&std::path::Path>,
    ) -> Result<(a2m_policy::AutonomyStep, a2m_policy::EffectiveLevel), Failure> {
        let facts = self.autonomy_facts()?;
        let call = AutonomyCall {
            project: project.and_then(project_name),
            target: Some(target.clone()),
            environment: None,
            toolset: self.toolset_for_decision(caller.toolset.as_ref()).await,
            operation: None,
            connection: None,
        };
        self.store()?
            .read(move |tx| {
                let fact = facts.fact(tx, &call, None)?;
                let step = fact.step(a2m_core::EffectClass::Write, a2m_core::Hazard::None, true);
                Ok((step, fact.effective))
            })
            .await
    }
}

/// What the page of an `autonomy.grant` shows: each grant it makes, in
/// full, what its level allows, and the asker's reason as theirs.
///
/// # Errors
///
/// What [`asked`] refuses, before anyone is asked.
pub(crate) fn grant_lines(
    input: &serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<String>, Failure> {
    let text = |key: &str| input.get(key).and_then(serde_json::Value::as_str);
    let made = asked(
        text("level"),
        text("scope"),
        text("preset"),
        input
            .get("expires_in_minutes")
            .and_then(serde_json::Value::as_i64),
    )?;
    let mut lines = Vec::new();
    if let Some(name) = text("preset")
        && let Some(found) = preset(name)
    {
        lines.push(format!("The preset `{}`: {}", found.name, found.about));
    }
    for grant in &made {
        lines.push(asked_line(grant));
        lines.push(format!(
            "Under `{}`, {}.",
            grant.level,
            level_words(grant.level)
        ));
    }
    lines.push(
        "The narrowest scope that covers a call wins. You can revoke a grant at any time with `anything2mcp autonomy revoke`; after it ends, the next write asks you again."
            .to_owned(),
    );
    if let Some(reason) = text("reason") {
        lines.push(format!(
            "The program that asked gave this reason, in its own words, which the engine did not check: {reason}"
        ));
    }
    lines.push(
        "A program asked for this page. Press only if you mean to let an agent do this without asking you."
            .to_owned(),
    );
    Ok(lines)
}

/// The lines the publish page shows first about the installation's
/// `autonomy.toml`: the sentence of [`administrator_warning`], the same
/// one `doctor.run` and `autonomy.status` give, when a grant came from the
/// file and the engine runs as the administrator; none otherwise.
#[must_use]
pub(crate) fn publish_lines(installed: &Installed) -> Vec<String> {
    administrator_warning(installed).into_iter().collect()
}

/// What `doctor.run`, `autonomy.status`, and the publish page say when the
/// engine runs as the administrator and a grant came from the
/// installation's file: such an agent could have written the file itself
/// (decision 0505, point 3). `None` otherwise.
#[must_use]
pub fn administrator_warning(installed: &Installed) -> Option<String> {
    (installed.as_administrator == Some(true) && !installed.grants.is_empty()).then(|| {
        format!(
            "{} grant(s) came from the installation's `{}`, and the engine runs as the administrator: an agent running as the administrator can write this file, and so grant itself any level.",
            installed.grants.len(),
            installed
                .path
                .as_ref()
                .map_or_else(|| AUTONOMY_FILE_NAME.to_owned(), |path| path.display().to_string())
        )
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "a test: a helper that cannot do its work stops the test"
    )]

    use super::{Installed, administrator_warning, publish_lines};
    use crate::settings::{InstallationKeeper, Settings, SourceFile, Sources};

    /// The publish page says the doctor's sentence when a grant came from
    /// the installation's file and the engine runs as the administrator,
    /// and says nothing of it in every other case (package AU13).
    #[test]
    fn the_publish_page_names_an_administrators_file_grant_as_the_doctor_does() {
        let settings = Settings::load(&Sources {
            autonomy: Some(SourceFile::new(
                "autonomy.toml",
                "[[grant]]\npreset = \"ci-headless\"\n",
            )),
            autonomy_kept_by: InstallationKeeper::Administrator,
            ..Sources::none()
        })
        .unwrap();
        let now = a2m_core::Timestamp::from_unix_millis(1_800_000_000_000);
        let person = a2m_core::PrincipalId::from_bytes([7; 16]);
        let mut installed = Installed::of(&settings, person, now);
        assert!(!installed.grants.is_empty());

        installed.as_administrator = Some(true);
        let lines = publish_lines(&installed);
        assert_eq!(lines.len(), 1);
        assert_eq!(Some(&lines[0]), administrator_warning(&installed).as_ref());
        assert!(
            lines[0].contains("an agent running as the administrator can write this file"),
            "{lines:?}"
        );

        for not_said in [Some(false), None] {
            installed.as_administrator = not_said;
            assert!(publish_lines(&installed).is_empty(), "{not_said:?}");
        }
        // No grant from the file: nothing to say, as the administrator too.
        let none = Installed {
            as_administrator: Some(true),
            ..Installed::default()
        };
        assert!(publish_lines(&none).is_empty());
    }
}

//! The autonomy actions (spec section 227, decision 0505): `autonomy.grant`,
//! the person's act that stores a grant; `autonomy.revoke`, the person's act
//! that withdraws one; `autonomy.request`, by which an agent asks its person
//! for a level and changes nothing; and `autonomy.status`, which says the
//! level in force and why.
//!
//! A grant is stored only here, and only when the call was carried out from
//! the engine's page with a proof of presence given for that act: the
//! dispatcher sends every call of `autonomy.grant` to the page, a person's
//! at a terminal too, and this handler refuses any other way in.

use a2m_core::{GrantId, Timestamp};
use a2m_ledger::Durability;
use a2m_policy::{AutonomyGrant, GrantSource};
use serde_json::{Value as Json, json};

use super::handler;
use crate::autonomy::{self as grants, scope_text};
use crate::codes;
use crate::dispatch::Output;

/// A grant as an answer shows it.
pub(crate) fn grant_json(
    grant: &AutonomyGrant,
    preset: Option<&str>,
    revoked_at: Option<Timestamp>,
) -> Json {
    json!({
        "grant": grant.id.to_string(),
        "level": grant.level.as_str(),
        "scope": scope_text(&grant.scope),
        "expires_at": grant.expires_at.map(Timestamp::as_unix_millis),
        "granted_by": grant.granted_by.to_string(),
        "granted_at": grant.granted_at.as_unix_millis(),
        "source": grant.source.as_str(),
        "preset": preset,
        "revoked_at": revoked_at.map(Timestamp::as_unix_millis),
    })
}

/// One call `autonomy.status` is asked about: what it is shown as, the
/// call, and, for a tool, its effect class and hazard.
type Asked = (
    Json,
    a2m_policy::AutonomyCall,
    Option<(a2m_core::EffectClass, a2m_core::Hazard)>,
);

fn not_from_page() -> a2m_core::Failure {
    codes::policy(
        codes::PERSON_REQUIRED,
        "An autonomy grant is made only on the engine's page, by its person's press and presence prompt; nothing else completes one.",
        "Give the person the page's link that `autonomy.grant` or `autonomy.request` answered; they read the grant there and press.",
    )
}

handler!(
    /// `autonomy.grant`: stores the grants the person read on the page and
    /// pressed for, each counting from now.
    autonomy_grant,
    |kernel, call| {
        let from_page = call
            .presence
            .as_ref()
            .is_some_and(|proof| proof.act().is_some());
        if !from_page {
            return Err(not_from_page());
        }
        let Some(person) = call.caller.principal.person() else {
            return Err(not_from_page());
        };
        let asked = grants::asked(
            call.text("level"),
            call.text("scope"),
            call.text("preset"),
            call.int("expires_in_minutes"),
        )?;
        let workspace = call.caller.principal.workspace;
        let made = kernel
            .store()?
            .write(Durability::Synced, move |tx| {
                let now = tx.now();
                let mut made = Vec::with_capacity(asked.len());
                for asked in asked {
                    let grant = AutonomyGrant {
                        id: GrantId::from_parts(now, tx.random()?)?,
                        level: asked.level,
                        scope: asked.scope,
                        record_filter: None,
                        expires_at: asked.lasts_ms.map(|ms| {
                            Timestamp::from_unix_millis(now.as_unix_millis().saturating_add(ms))
                        }),
                        granted_by: person,
                        granted_at: now,
                        source: GrantSource::Presence,
                    };
                    grant.check()?;
                    grants::insert(tx, workspace, &grant, asked.preset)?;
                    // The grant joins the audit log in the transaction
                    // that stores it.
                    tx.audit().append(&a2m_ledger::AuditEntry {
                        workspace,
                        actor: person.to_string(),
                        action: "autonomy.grant".to_owned(),
                        subject: grant.id.to_string(),
                        detail: json!({
                            "level": grant.level.as_str(),
                            "scope": scope_text(&grant.scope),
                            "expires_at": grant.expires_at.map(Timestamp::as_unix_millis),
                        })
                        .to_string(),
                    })?;
                    made.push(grant_json(&grant, asked.preset, None));
                }
                Ok(made)
            })
            .await?;
        Ok(Output::ok(json!({"grants": made})))
    }
);

handler!(
    /// `autonomy.revoke`: withdraws one grant its person made.
    autonomy_revoke,
    |kernel, call| {
        let text = call.required("grant")?;
        let id: GrantId = text.parse().map_err(|_| {
            codes::input(
                codes::SCHEMA_INVALID,
                format!("`{}` is not a grant's identifier.", codes::shown(text)),
                "Call `autonomy.status` to see each grant with its identifier.",
            )
        })?;
        if kernel
            .inner
            .autonomy
            .grants
            .iter()
            .any(|grant| grant.id == id)
        {
            return Err(codes::policy(
                codes::AUTONOMY_GRANT_OF_FILE,
                "This grant came from the installation's `autonomy.toml`, which only an administrator changes.",
                "Have the administrator take the grant out of the file; it ends at the next start of the engine.",
            ));
        }
        let person = call.caller.principal.person().ok_or_else(|| {
            codes::policy(
                codes::PERSON_REQUIRED,
                "A grant is revoked by its person, and this caller acts for no person.",
                "Ask the person to revoke it themselves.",
            )
        })?;
        let workspace = call.caller.principal.workspace;
        let revoked = kernel
            .store()?
            .write(Durability::Synced, move |tx| {
                let own = grants::stored(tx, workspace)?
                    .iter()
                    .any(|stored| stored.grant.id == id && stored.grant.granted_by == person);
                if !own {
                    return Ok(None);
                }
                let revoked = grants::revoke(tx, workspace, id, person)?;
                if revoked {
                    tx.audit().append(&a2m_ledger::AuditEntry {
                        workspace,
                        actor: person.to_string(),
                        action: "autonomy.revoke".to_owned(),
                        subject: id.to_string(),
                        detail: "{}".to_owned(),
                    })?;
                }
                Ok(Some(revoked))
            })
            .await?;
        match revoked {
            None => Err(codes::input(
                codes::NOT_FOUND,
                "No grant of yours has that identifier.",
                "Call `autonomy.status` to see each grant with its identifier.",
            )),
            Some(revoked) => {
                let output = Output::ok(json!({"grant": id.to_string(), "revoked": revoked}));
                Ok(if revoked {
                    output
                } else {
                    output.warn("The grant was revoked already; nothing changed.")
                })
            }
        }
    }
);

handler!(
    /// `autonomy.request`: an agent asks its person for a level. Nothing
    /// is granted here: the grant is handed to the person surface as
    /// `autonomy.grant`, a person's act, and the answer is the page's link.
    autonomy_request,
    |kernel, call| {
        let settings = kernel.settings();
        if settings.flag("autonomy.requests") == Some(false) {
            return Err(codes::policy(
                codes::AUTONOMY_REQUESTS_OFF,
                "The setting `autonomy.requests` is off, so no level may be asked for.",
                "Go on at the level in force; `autonomy.status` says which.",
            ));
        }
        let asked = grants::asked(
            call.text("level"),
            call.text("scope"),
            call.text("preset"),
            call.int("expires_in_minutes"),
        )?;
        let ceiling: a2m_core::AutonomyLevel = settings
            .text("autonomy.request_ceiling")
            .and_then(|word| word.parse().ok())
            .unwrap_or(a2m_core::AutonomyLevel::Ask);
        let highest = grants::highest(&asked);
        if highest.rank() > ceiling.rank() {
            return Err(codes::policy(
                codes::AUTONOMY_ABOVE_CEILING,
                format!(
                    "`{highest}` is above `{ceiling}`, the highest level `autonomy.request_ceiling` lets an agent ask for."
                ),
                format!("Ask for `{ceiling}` or lower, or go on at the level in force."),
            ));
        }
        let def = kernel
            .actions()
            .get(&"autonomy.grant".parse()?)
            .cloned()
            .ok_or_else(|| {
                codes::input(
                    codes::ACTION_NOT_BUILT,
                    "`autonomy.grant` is not in this engine's registry.",
                    "Call `action.search` to see which actions are built.",
                )
            })?;
        let mut input = serde_json::Map::new();
        for key in ["level", "scope", "preset", "reason"] {
            if let Some(text) = call.text(key) {
                input.insert(key.to_owned(), json!(text));
            }
        }
        if let Some(minutes) = call.int("expires_in_minutes") {
            input.insert("expires_in_minutes".to_owned(), json!(minutes));
        }
        kernel
            .ask_person(
                &def,
                &call.caller,
                input,
                (call.project.clone(), call.project_refused.clone()),
            )
            .await
    }
);

handler!(
    /// `autonomy.status`: the level in force for a tool, or at each scope
    /// a grant names, the grant that set it, and why. Reads only.
    autonomy_status,
    |kernel, call| {
        let facts = kernel.autonomy_facts()?;
        let toolset = kernel
            .toolset_for_decision(call.caller.toolset.as_ref())
            .await;
        let project = call.project.as_deref().and_then(grants::project_name);
        let mut calls: Vec<Asked> = Vec::new();
        if let Some(name) = call.text("tool") {
            let tool = a2m_core::OperationName::new(name).map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    format!("`{}` is not a tool's name.", codes::shown(name)),
                    "Call `tool.search` to list the published tools.",
                )
            })?;
            let found = kernel.find_tool(&tool).await?;
            let environment = match call.text("environment") {
                Some(text) => a2m_core::Environment::new(text).map_err(|_| {
                    codes::input(
                        codes::SCHEMA_INVALID,
                        format!("`{}` is not an environment's name.", codes::shown(text)),
                        "Name one of the environments the target declares.",
                    )
                })?,
                None => found
                    .compiled_target
                    .default_environment()
                    .map(|environment| environment.name.clone())
                    .ok_or_else(|| {
                        codes::input(
                            codes::SCHEMA_INVALID,
                            "The tool's target declares no default environment.",
                            "Name an environment with `environment`.",
                        )
                    })?,
            };
            calls.push((
                json!({"tool": tool.as_str(), "target": found.target.as_str(), "environment": environment.as_str()}),
                a2m_policy::AutonomyCall {
                    project: project.clone(),
                    target: Some(found.target.clone()),
                    environment: Some(environment),
                    toolset: toolset.clone(),
                    operation: Some(tool),
                    connection: None,
                },
                Some(found.effect()),
            ));
        }
        let workspace = facts.workspace;
        let file_presets = kernel.inner.autonomy.presets.clone();
        let file_ids: Vec<GrantId> = kernel
            .inner
            .autonomy
            .grants
            .iter()
            .map(|grant| grant.id)
            .collect();
        let (effective, in_force) = kernel
            .store()?
            .read(move |tx| {
                let now = tx.now();
                let all = facts.grants(tx)?;
                let in_force: Vec<AutonomyGrant> = all
                    .iter()
                    .filter(|grant| grant.in_force_at(now))
                    .cloned()
                    .collect();
                // With no tool named: the level at each scope a grant in
                // force names, and at the default.
                if calls.is_empty() {
                    let mut scopes: Vec<a2m_policy::AutonomyScope> =
                        vec![a2m_policy::AutonomyScope::Default];
                    for grant in &in_force {
                        if !scopes.contains(&grant.scope) {
                            scopes.push(grant.scope.clone());
                        }
                    }
                    for scope in scopes {
                        let mut at = a2m_policy::AutonomyCall::default();
                        match &scope {
                            a2m_policy::AutonomyScope::Default => {}
                            a2m_policy::AutonomyScope::Project(name) => {
                                at.project = Some(name.clone())
                            }
                            a2m_policy::AutonomyScope::Target(name) => {
                                at.target = Some(name.clone())
                            }
                            a2m_policy::AutonomyScope::Environment(name) => {
                                at.environment = Some(name.clone())
                            }
                            a2m_policy::AutonomyScope::Toolset(name) => {
                                at.toolset = Some(name.clone())
                            }
                            a2m_policy::AutonomyScope::Operation(name) => {
                                at.operation = Some(name.clone())
                            }
                            a2m_policy::AutonomyScope::Connection(name) => {
                                at.connection = Some(name.clone())
                            }
                        }
                        calls.push((json!({"scope": scope_text(&scope)}), at, None));
                    }
                }
                let mut effective = Vec::with_capacity(calls.len());
                for (about, at, effect) in calls {
                    let fact = facts.fact(tx, &at, None)?;
                    let mut entry = about;
                    entry["level"] = json!(fact.effective.level.as_str());
                    entry["grant"] = json!(fact.effective.grant.map(|grant| grant.to_string()));
                    entry["granted_at_scope"] = json!(fact.effective.scope.as_str());
                    entry["reason"] = json!(fact.effective.reason.as_str());
                    if let Some(grant) = fact
                        .effective
                        .grant
                        .and_then(|id| all.iter().find(|grant| grant.id == id))
                    {
                        entry["source"] = json!(grant.source.as_str());
                        entry["expires_at"] =
                            json!(grant.expires_at.map(Timestamp::as_unix_millis));
                    }
                    if let Some((class, hazard)) = effect {
                        // What a write of this tool would come to now, the
                        // limits counted: `run`, `ask`, `refuse`, or
                        // `preview`. A read runs at every level.
                        let step = fact.step(class, hazard, false);
                        entry["effect"] = json!(class.as_str());
                        entry["call"] = json!(step.outcome.as_str());
                        if let Some(limit) = step.limit {
                            entry["limit"] = json!(limit.as_str());
                        }
                    }
                    effective.push(entry);
                }
                Ok((effective, in_force))
            })
            .await?;
        let stored_presets = kernel
            .store()?
            .read(move |tx| grants::stored(tx, workspace))
            .await?;
        let shown: Vec<Json> = in_force
            .iter()
            .map(|grant| {
                let preset = match file_ids.iter().position(|id| *id == grant.id) {
                    Some(at) => file_presets.get(at).copied().flatten().map(str::to_owned),
                    None => stored_presets
                        .iter()
                        .find(|stored| stored.grant.id == grant.id)
                        .and_then(|stored| stored.preset.clone()),
                };
                grant_json(grant, preset.as_deref(), None)
            })
            .collect();
        let installed = &kernel.inner.autonomy;
        let mut out = json!({"effective": effective, "grants": shown});
        let mut warnings = Vec::new();
        if let Some(path) = &installed.path {
            let mut file =
                json!({"path": path.display().to_string(), "grants": installed.grants.len()});
            if let Some(refused) = &installed.refused {
                file["refused"] =
                    json!({"code": refused.code().as_str(), "message": refused.message()});
                warnings.push(refused.message().to_owned());
            }
            if let Some(warning) = grants::administrator_warning(installed) {
                file["warning"] = json!(warning);
                warnings.push(warning);
            }
            out["file"] = file;
        }
        let mut output = Output::ok(out);
        for warning in warnings {
            output = output.warn(warning);
        }
        Ok(output)
    }
);

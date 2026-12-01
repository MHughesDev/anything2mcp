//! `endpoints.infer` (package E2d): the endpoints a finished scout's stored
//! recordings show, and the drafts that follow from them by rule, held.
//!
//! Decision 0400 kept the action for running the inference again over
//! stored findings, and decision 0521 for reverse engineering at build
//! time. Nothing here reaches the system. The inference itself is the
//! pack's: an `exchange` finding is a request a capture kept by structure,
//! and an `endpoint` finding is what the pack worked out from them, its
//! path template, query names, and the shapes of body and answer, never a
//! value. The kernel reads them as stored, hands them to the drafter of
//! the engine's own registry, the one a scout's draft stage runs, and says
//! what it drafted, what it held, and what it did not draft and why.
//!
//! Handed `file`, a saved traffic file of the project's `inputs` folder,
//! it is a fresh scout handed that file under [`TRAFFIC_FILE`], and has no
//! logic of its own, as `spec.import` is: the pack that reads such a file
//! makes the findings, and the scout drafts them as it drafts a capture's
//! (decision 0525).

use a2m_core::{Finding, RunId, TargetName};
use a2m_ledger::Durability;
use serde_json::{Value as Json, json};

use super::handler;
use super::scout::{
    draft, findings_of, folder_of, named_scout, newest_scout, no_such_scout, open_questions,
    project_key, scout_run, stored_stages, untrusted,
};
use crate::codes;
use crate::dispatch::{Next, Output};

/// The name a saved traffic file is handed to the discoverers under: the
/// name the web probe's reader of such a file declares (decision 0525).
/// A target none of whose discoverers reads it is refused by `scout.run`,
/// with the names they do read.
const TRAFFIC_FILE: &str = "traffic";

/// The kinds of finding that are recordings: a request seen, and the
/// endpoint worked out from such requests.
const RECORDED: [&str; 2] = ["exchange", "endpoint"];

/// One `endpoint` finding as the answer lists it: what the engine knows of
/// it in its own words, and what the pack found under `untrusted`.
fn endpoint_json(finding: &Finding) -> Json {
    json!({
        "finding": finding.id().to_string(),
        "level": finding.level().as_str(),
        "source": finding.source().as_str(),
        "coverage": finding.coverage().as_str(),
        "limitations": finding.limitations().iter().map(|limit| limit.code.as_str()).collect::<Vec<_>>(),
        "found": untrusted(json!(finding.found())),
    })
}

handler!(
    /// `endpoints.infer`: the endpoints of a finished scout's recordings,
    /// the newest of the target or the one named, drafted again by rule
    /// into the target's folder. With `file`, a fresh scout handed a saved
    /// traffic file (decision 0525). Never writes to the system.
    endpoints_infer,
    |kernel, call| {
        if let Some(file) = call.text("file").map(str::to_owned) {
            if call.text("scout").is_some() {
                return Err(codes::input(
                    codes::SCHEMA_INVALID,
                    "`file` and `scout` are two sources of recordings; a call names one.",
                    "Leave `scout` out to read the file, or `file` out to infer again from the scout's recordings.",
                ));
            }
            let mut call = call;
            call.input.remove("file");
            call.input
                .insert("files".to_owned(), json!({ TRAFFIC_FILE: file }));
            call.input.insert("fresh".to_owned(), json!(true));
            return scout_run(kernel, call).await;
        }
        let target = TargetName::new(call.required("target")?)?;
        let principal = &call.caller.principal;
        let (workspace, person) = (principal.workspace, principal.principal.id);
        let project = project_key(&call);
        let asked: Option<RunId> = match call.text("scout") {
            Some(text) => Some(text.parse().map_err(|_| no_such_scout(&target))?),
            None => None,
        };
        let named = target.clone();
        let stages = kernel
            .store()?
            .read(move |tx| {
                let scout = match asked {
                    Some(id) => named_scout(tx, &workspace, &person, &named, &project, id)?
                        .filter(|scout| scout.finished_at.is_some()),
                    None => newest_scout(tx, &workspace, &person, &named, &project, true)?,
                };
                let Some(scout) = scout else {
                    return Ok(None);
                };
                Ok(Some((scout.id, stored_stages(tx, scout.id)?)))
            })
            .await?;
        let Some((scout, stages)) = stages else {
            return Err(no_such_scout(&target));
        };
        let runs: std::collections::BTreeMap<String, String> = stages
            .get(&1)
            .and_then(|identified| serde_json::from_value(identified["runs"].clone()).ok())
            .unwrap_or_default();
        let from = stages
            .get(&0)
            .and_then(|first| first.get("from"))
            .and_then(Json::as_str)
            .unwrap_or("scout")
            .to_owned();
        let (findings, _) = findings_of(kernel, workspace, &target, &runs).await?;
        let recorded: Vec<Finding> = findings
            .into_iter()
            .filter(|finding| RECORDED.contains(&finding.kind().as_str()))
            .collect();
        if recorded.is_empty() {
            return Err(codes::input(
                codes::NOTHING_TO_INFER,
                format!(
                    "The scout {scout} of the target `{target}` stored no request it saw, so no endpoint can be inferred from it."
                ),
                "Ask for a capture of your person's use with `capture.start`, or hand a saved traffic file of the project's `inputs` folder with `file`.",
            ));
        }
        let Some(folder) = folder_of(&call, &target).await? else {
            return Err(codes::input(
                codes::NOT_FOUND,
                format!(
                    "The call is not made in a project that holds the folder of the target `{target}`, so nothing can be drafted."
                ),
                "Call it from the project that holds the target's folder.",
            ));
        };
        let endpoints: Vec<Json> = recorded
            .iter()
            .filter(|finding| finding.kind().as_str() == "endpoint")
            .map(endpoint_json)
            .collect();
        let exchanges = recorded
            .iter()
            .filter(|finding| finding.kind().as_str() == "exchange")
            .count();
        let (drafted, asked) = draft(kernel, folder, recorded).await?;
        let named = target.clone();
        kernel
            .store()?
            .write(Durability::Synced, move |tx| {
                open_questions(tx, workspace, &named, &asked)
            })
            .await?;
        let result = json!({
            "target": target.as_str(),
            "scout_id": scout.to_string(),
            "from": from,
            "exchanges": exchanges,
            "endpoints": endpoints,
            "drafted": drafted,
            "dependencies": {
                "state": "not_looked_at",
                "why": "The tokens and identifiers one request takes from another's answer are not inferred yet.",
            },
        });
        Ok(Output::ok(result).then(Next::new(
            "target.status",
            json!({"target": target.as_str()}),
            "to see what waits: each held draft waits on its question",
        )))
    }
);

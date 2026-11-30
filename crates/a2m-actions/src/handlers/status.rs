//! `target.status` with no target (decision 0496, point 2): for every
//! target of the project, what waits, and on whom. The person: an act that
//! waits on the engine's page, such as a publish to carry out, a sign-in,
//! a secret to type, or a repair to accept. The agent: the next step of
//! the target's own status, such as a trial, a lint, or `draft.ready`.
//! Each target's status is `target.status` itself, dispatched for the same
//! caller; nothing is changed.

use a2m_core::Failure;
use serde_json::{Value as Json, json};

use super::build::off_thread;
use super::step;
use crate::dispatch::{Call, Next, Output};
use crate::kernel::Kernel;

/// The acts that wait for the caller's person on a page, by the target
/// each names.
fn acts_of(waiting: &[Json], target: &str) -> Vec<Json> {
    waiting
        .iter()
        .filter(|act| act["target"] == target)
        .cloned()
        .collect()
}

/// The words for one act that waits, as the answer's text names it.
fn act_words(act: &Json) -> String {
    match act["action"].as_str().unwrap_or_default() {
        "version.publish" => "a publish to carry out".to_owned(),
        "session.login" => "a sign-in".to_owned(),
        "secret.set" => format!(
            "the secret `{}` to type",
            act["name"].as_str().unwrap_or_default()
        ),
        "repair.accept" => "a repair to accept".to_owned(),
        other => format!("`{other}` to carry out"),
    }
}

/// Every target of the project, each with what waits and on whom.
pub(crate) async fn every_target(kernel: &Kernel, call: Call) -> Result<Output, Failure> {
    let folder = call.project_folder()?.to_path_buf();
    let names = off_thread(move || super::drafts::project_targets(&folder)).await?;
    let waiting = call
        .caller
        .principal
        .person()
        .map(|person| kernel.acts_waiting(person))
        .unwrap_or_default();
    let mut targets = Vec::with_capacity(names.len());
    let mut lines = Vec::new();
    let mut first_agent: Option<Next> = None;
    for name in &names {
        let status = step(kernel, &call, "target.status", json!({"target": name})).await;
        let result = status.result.clone().unwrap_or(Json::Null);
        let acts = acts_of(&waiting, name);
        let state = result["state"].as_str().unwrap_or("unknown").to_owned();
        let (on, why) = if !acts.is_empty() {
            let what: Vec<String> = acts.iter().map(act_words).collect();
            (
                "person",
                format!(
                    "The person: {}, on the engine's page at each act's `link`.",
                    what.join(", ")
                ),
            )
        } else if let Some(error) = &status.error {
            (
                "agent",
                format!(
                    "The agent: its status failed with `{}`. {}",
                    error.code, error.fix
                ),
            )
        } else if state == "published"
            && status
                .next
                .as_ref()
                .is_some_and(|next| next.action == "tool.search")
        {
            ("nobody", "Nothing: a version is published.".to_owned())
        } else {
            (
                "agent",
                format!(
                    "The agent: `{}`, {}.",
                    status
                        .next
                        .as_ref()
                        .map_or("target.status", |next| next.action.as_str()),
                    status
                        .next
                        .as_ref()
                        .map_or("to see where it stands", |next| next.when.as_str())
                ),
            )
        };
        if on == "agent" && first_agent.is_none() {
            first_agent.clone_from(&status.next);
        }
        lines.push(format!("`{name}` ({state}): waits on {why}"));
        let mut entry = json!({
            "target": name,
            "state": state,
            "waiting_on": on,
            "why": why,
            "waiting": acts,
            "next": status.next.as_ref().map(Next::to_result_json),
        });
        if let Some(error) = &status.error {
            entry["error"] = error.to_json();
        }
        targets.push(entry);
    }
    // An act that waits for the person and names no target of the project
    // is named as well.
    let others: Vec<Json> = waiting
        .iter()
        .filter(|act| !names.iter().any(|name| act["target"] == name.as_str()))
        .cloned()
        .collect();
    for act in &others {
        lines.push(format!(
            "Waits on the person: {}, on the engine's page.",
            act_words(act)
        ));
    }
    if names.is_empty() {
        lines.push(
            "The project has no target yet: `target.wrap` with the system's address wraps one."
                .to_owned(),
        );
    }
    let next = if let Some(next) = first_agent {
        next
    } else if !waiting.is_empty() {
        Next::new(
            "target.status",
            json!({}),
            "after the person has carried out what waits on the engine's page, at each `link`; until then there is nothing to do",
        )
    } else if names.is_empty() {
        Next::new(
            "target.wrap",
            json!({"address": "<address>"}),
            "with the address of the system to wrap in place of `<address>`, and its `kind`",
        )
    } else {
        Next::new("tool.search", json!({}), "to see the published tools")
    };
    Ok(Output::ok(json!({
        "targets": targets,
        "waiting_for_person": waiting,
        "text": lines.join("\n"),
    }))
    .then(next))
}

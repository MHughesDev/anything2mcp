//! `drift.report` (decision 0496, point 2): what a drift stopped, and what
//! moves it on. Each drift mark a canary or a run left (decisions 0380 and
//! 0396): the knowledge it marks, the bindings and the published tools it
//! stops now, and when it was made; and each repair that waits for a
//! person on the engine's page (decision 0492). Each with its next step.
//! It reads what is kept, and changes nothing.

use a2m_core::TargetName;
use a2m_engine::DriftKnowledge;
use serde_json::{Value as Json, json};

use super::handler;
use crate::dispatch::{Next, Output};
use crate::drift::{self, Marks};

handler!(
    /// `drift.report`: the drift marks of one target, or of every target
    /// with a published version, each with what it stops and its next step,
    /// and the repairs that wait for the caller's person. Read only.
    drift_report,
    |kernel, call| {
        let workspace = call.caller.principal.workspace;
        let asked = call.text("target").map(TargetName::new).transpose()?;
        let (compiled_targets, _) = kernel.current_compiled_targets().await?;
        let chosen: Vec<_> = compiled_targets
            .into_iter()
            .filter(|(name, _, _)| asked.as_ref().is_none_or(|asked| asked == name))
            .collect();
        let waiting: Vec<Json> = call
            .caller
            .principal
            .person()
            .map(|person| kernel.acts_waiting(person))
            .unwrap_or_default()
            .into_iter()
            .filter(|act| act["action"] == "repair.accept")
            .filter(|act| {
                asked
                    .as_ref()
                    .is_none_or(|asked| act["target"] == asked.as_str())
            })
            .collect();
        let mut marks = Vec::new();
        let mut lines = Vec::new();
        let mut first: Option<Next> = None;
        for (target, _, compiled_target) in &chosen {
            let named = target.clone();
            let held = kernel
                .store()?
                .read(move |tx| drift::marks(tx, workspace, named.as_str()))
                .await?;
            let unavailable = drift::unavailable(compiled_target, &held);
            let held = match held {
                Marks::Read(held) => held,
                Marks::Unreadable => {
                    // What a mark said is not known, and unknown means stop:
                    // every tool of the target is stopped.
                    let next = Next::new(
                        "doctor.run",
                        json!({}),
                        "a drift mark of this target cannot be read, so every tool of it is stopped; the store's check names the fix",
                    );
                    lines.push(format!(
                        "`{target}`: a drift mark cannot be read, so every tool of it is stopped."
                    ));
                    first.get_or_insert_with(|| next.clone());
                    marks.push(json!({
                        "target": target.as_str(),
                        "unreadable": true,
                        "tools_unavailable": unavailable.keys().map(|tool| tool.as_str()).collect::<Vec<_>>(),
                        "next": next.to_result_json(),
                    }));
                    continue;
                }
            };
            for one in held {
                let (kind, knowledge) = match &one.mark.knowledge {
                    DriftKnowledge::Entry { .. } => ("entry", one.entry.clone()),
                    DriftKnowledge::Binding(_) => {
                        ("binding", one.mark.operation.as_str().to_owned())
                    }
                };
                let stops: Vec<Json> =
                    a2m_engine::drift_covers(compiled_target, std::slice::from_ref(&one.mark))
                        .into_iter()
                        .map(|(tool, mode)| json!({"tool": tool.as_str(), "mode": mode.as_str()}))
                        .collect();
                let tools: Vec<&str> = unavailable
                    .iter()
                    .filter(|(_, why)| why.knowledge == knowledge)
                    .map(|(tool, _)| tool.as_str())
                    .collect();
                let repair = waiting.iter().find(|act| {
                    act["target"] == target.as_str() && act["knowledge"] == knowledge.as_str()
                });
                let (on, next) = match (repair, kind) {
                    (Some(_), _) => (
                        "person",
                        Next::new(
                            "drift.report",
                            json!({"target": target.as_str()}),
                            "after the person has accepted or declined the repair that waits on the engine's page, at its `link`; then publish the drafts as any others",
                        ),
                    ),
                    (None, "entry") => (
                        "agent",
                        Next::new(
                            "discover.run",
                            json!({"target": target.as_str()}),
                            &format!(
                                "to take the shape of the surface now; then `repair.propose` with `target` `{target}`, `knowledge` `{knowledge}`, and the new finding's identifier as `now`, from `finding.list`"
                            ),
                        ),
                    ),
                    (None, _) => (
                        "agent",
                        Next::new(
                            "draft.try",
                            json!({"target": target.as_str(), "tool": one.mark.operation.as_str()}),
                            "to see the binding as it fails now; correct it with `draft.write`, then publish the drafts again",
                        ),
                    ),
                };
                first.get_or_insert_with(|| next.clone());
                lines.push(format!(
                    "`{target}`: `{knowledge}` drifted through `{}` on `{}`, and stops {} binding(s); {} tool(s) cannot be called now. Waits on the {on}.",
                    one.mark.mode,
                    one.mark.surface,
                    stops.len(),
                    tools.len()
                ));
                marks.push(json!({
                    "target": target.as_str(),
                    "kind": kind,
                    "knowledge": knowledge,
                    "surface": one.mark.surface.as_str(),
                    "mode": one.mark.mode.as_str(),
                    "operation": one.mark.operation.as_str(),
                    "code": one.code,
                    "run_id": one.run,
                    "marked_at": one.found_at,
                    "stops": stops,
                    "tools_unavailable": tools,
                    "waiting_on": on,
                    "repair": repair.cloned(),
                    "next": next.to_result_json(),
                }));
            }
        }
        if marks.is_empty() {
            lines.push(match &asked {
                Some(target) => format!("`{target}` has no drift mark: nothing is stopped."),
                None => "No target has a drift mark: nothing is stopped.".to_owned(),
            });
        }
        let next = first.unwrap_or_else(|| {
            Next::new(
                "tool.search",
                json!({}),
                "nothing is stopped by a drift: the published tools are called as they are",
            )
        });
        Ok(Output::ok(json!({
            "marks": marks,
            "repairs_waiting": waiting,
            "targets": chosen.iter().map(|(name, _, _)| name.as_str()).collect::<Vec<_>>(),
            "text": lines.join("\n"),
        }))
        .then(next))
    }
);

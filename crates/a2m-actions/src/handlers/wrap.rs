//! `target.wrap` (decision 0496, point 2): the first task of the
//! developer's agent as one action. It is the `add` shortcut, run as its
//! steps are written in [`crate::SHORTCUTS`], each the existing action
//! dispatched for the same caller, with two things the shortcut leaves to
//! the person: a folder that is not a project yet is made one, as `init`
//! makes it, and a name left out is derived from the address by a fixed
//! rule. The action adds no power: each step is decided by the policy
//! engine and checked by its own handler.
//!
//! It is resumable as `scout.run` is: a target already in the project is
//! not added again, and an unfinished scout goes on from its last finished
//! stage. It takes no `wait_seconds`: the scout waits for each run as long
//! as `scout.run` waits by default, so that a door that sets a wait of its
//! own for a run it follows (the MCP door) does not cut the scout's.

use std::path::PathBuf;

use a2m_core::{Failure, FailureCode, TargetName};
use a2m_provider::EntryKind;
use serde_json::{Map, Value as Json, json};

use super::build::{off_thread, target_folder};
use super::handler;
use crate::codes;
use crate::dispatch::{Call, ExitClass, Next, Output, Request, Response};
use crate::faces::{SHORTCUTS, Shortcut};
use crate::kernel::Kernel;

/// The shortcut whose steps `target.wrap` runs.
const ADD: &str = "add";

/// The longest name the rule derives: a tool's name holds the target's,
/// then its module, object, and verb, in 64 characters.
const DERIVED_LONGEST: usize = 24;

/// The target's name derived from an address by a fixed rule: the host of a
/// URL, or the last part of a path, lowercased, every run of characters
/// other than a letter or a digit made one `_`; a host that is an address
/// of numbers is given `host_` before it, a name that would start with a
/// digit `t_`, and the name is cut to [`DERIVED_LONGEST`] characters. Of a
/// host name, the first label that is not `www` is taken, as `orders` of
/// `www.orders.example`. Nothing about the system is guessed: the rule
/// reads the text of the address and nothing else.
pub(crate) fn derived_name(address: &str) -> Option<String> {
    let text = address.trim();
    let (rest, url) = match text.split_once("://") {
        Some((_, rest)) => (rest, true),
        None => (text, false),
    };
    let rest = rest.replace('\\', "/");
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host = if let Some(inner) = authority.strip_prefix('[') {
        inner.split(']').next().unwrap_or_default().to_owned()
    } else {
        authority.split(':').next().unwrap_or_default().to_owned()
    };
    let numeric = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
        && host.chars().any(|c| c.is_ascii_digit())
        && (host.contains('.') || host.contains(':'));
    let raw = if numeric {
        format!("host_{host}")
    } else if !host.is_empty() && (url || !rest.contains('/')) {
        host.split('.')
            .find(|label| !label.is_empty() && *label != "www")
            .unwrap_or_default()
            .to_owned()
    } else {
        // A path: its last part, without what follows its last dot.
        let last = rest
            .split('/')
            .rfind(|part| !part.is_empty())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match last.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
            _ => last,
        }
    };
    let mut name = String::new();
    for c in raw.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            name.push(c);
        } else if !name.ends_with('_') && !name.is_empty() {
            name.push('_');
        }
    }
    let mut name = name.trim_matches('_').to_owned();
    if name.is_empty() {
        return None;
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert_str(0, "t_");
    }
    name.truncate(DERIVED_LONGEST);
    let name = name.trim_end_matches('_').to_owned();
    TargetName::new(&name).ok().map(|_| name)
}

/// The project folder the steps work in, and what `init` wrote, when the
/// folder was made a project here.
async fn project_of(kernel: &Kernel, call: &Call) -> Result<(PathBuf, Option<Json>), Failure> {
    if let Some(folder) = &call.project {
        return Ok((folder.clone(), None));
    }
    let Some(stated) = call.stated_project.clone() else {
        return Err(call.project_folder().err().unwrap_or_else(|| {
            codes::input(
                codes::PATH_NOT_ALLOWED,
                "This action works on a project folder, and the call names none.",
                "Start the agent's server with `--project` and the full path of a folder of your own.",
            )
        }));
    };
    // A folder that holds a project file and was refused all the same is
    // refused for that reason, which is not that it is no project.
    let looked = stated.clone();
    let holds_file = off_thread(move || {
        Ok(std::fs::symlink_metadata(looked.join(crate::settings::PROJECT_FILE_NAME)).is_ok())
    })
    .await?;
    if holds_file {
        return Err(call.project_folder().err().unwrap_or_else(|| {
            codes::input(
                codes::PATH_NOT_ALLOWED,
                "The project folder of this call is not used.",
                "Run it inside a project folder of your own.",
            )
        }));
    }
    let folder = kernel.unmade_project(&stated).await?;
    let made = folder.clone();
    let report = off_thread(move || crate::init::init_project(&made)).await?;
    // The folder is now a project: it is checked as any project folder is,
    // and held to this engine's store.
    let (checked, refused) = kernel.request_project(Some(folder)).await?;
    let Some(checked) = checked else {
        return Err(refused.unwrap_or_else(|| {
            codes::input(
                codes::PATH_NOT_ALLOWED,
                "The folder was made a project, and is not taken as one.",
                "Run `anything2mcp doctor` and read what it says of the project folder.",
            )
        }));
    };
    Ok((
        checked,
        Some(json!({"written": report.written, "kept": report.kept})),
    ))
}

/// A step dispatched for the caller in `project`: the same request a face
/// would make.
async fn step(
    kernel: &Kernel,
    call: &Call,
    project: &std::path::Path,
    action: &str,
    input: Json,
) -> Response {
    kernel
        .dispatch(Request {
            action: action.to_owned(),
            input,
            caller: call.caller.clone(),
            idempotency_key: None,
            project: Some(project.to_path_buf()),
            runs: call.runs.clone(),
        })
        .await
}

/// The failure a step's response carries, as a failure again.
fn failure_of(response: &Response) -> Option<Failure> {
    response.error.as_ref().map(|error| {
        Failure::new(
            error.class,
            FailureCode::new(&error.code).unwrap_or(FailureCode::SCHEMA_INVALID),
            error.message.clone(),
            error.fix.clone(),
        )
    })
}

/// The input of one step of the shortcut: its argument, the target's name,
/// and each of the shortcut's flags that the call gives.
fn step_input(
    shortcut: &Shortcut,
    action: &str,
    argument: Option<&str>,
    call: &Call,
    name: &str,
) -> Json {
    let mut input = Map::new();
    if let Some(argument) = argument {
        input.insert(argument.to_owned(), json!(name));
    }
    for option in shortcut
        .options
        .iter()
        .filter(|option| option.action == action)
    {
        if option.key.is_some() {
            continue;
        }
        if let Some(value) = call.input.get(option.flag) {
            input.insert(option.field.to_owned(), value.clone());
        }
    }
    Json::Object(input)
}

handler!(
    /// `target.wrap`: the `add` shortcut's steps as one action, with the
    /// project made where the folder is none yet and the name derived when
    /// it is left out (decision 0496, point 2).
    target_wrap,
    |kernel, call| {
        let address = call.required("address")?.to_owned();
        let name = match call.text("name") {
            Some(name) => TargetName::new(name)?.to_string(),
            None => derived_name(&address).ok_or_else(|| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "No target name can be derived from the address: it has no host and no path part of letters or digits.",
                    "Give `name`: lowercase letters, digits, and underscores, such as `example`.",
                )
            })?,
        };
        let target = TargetName::new(&name)?;
        let shortcut = SHORTCUTS
            .iter()
            .find(|shortcut| shortcut.word == ADD)
            .ok_or_else(|| {
                codes::input(
                    codes::ACTION_NOT_BUILT,
                    "The `add` shortcut is not defined in this build.",
                    "Run `target.add`, `scout.run`, and `scout.report` one by one.",
                )
            })?;
        let (project, made) = project_of(kernel, &call).await?;
        let shown_project = json!({
            "made": made.is_some(),
            "init": made.clone().unwrap_or(Json::Null),
        });
        let (folder, named) = (project.clone(), target.clone());
        let there = off_thread(move || {
            let at = target_folder(&folder, &named)?;
            Ok(matches!(
                at.join("target.yaml")?.entry_kind()?,
                EntryKind::File
            ))
        })
        .await?;
        let mut added = false;
        let mut warnings = Vec::new();
        let mut last: Option<Response> = None;
        for one in shortcut.steps {
            if one.action == "target.add" && there {
                continue;
            }
            let input = step_input(shortcut, one.action, one.argument, &call, &name);
            let response = step(kernel, &call, &project, one.action, input).await;
            warnings.extend(response.warnings.iter().cloned());
            if one.action == "target.add" {
                if !response.ok {
                    return Err(failure_of(&response).unwrap_or_else(|| {
                        codes::input(
                            codes::SCHEMA_INVALID,
                            "The target was not added.",
                            "Call `target.add` to see why.",
                        )
                    }));
                }
                added = true;
                continue;
            }
            if one.action == "scout.run" {
                let result = response.result.clone().unwrap_or(Json::Null);
                let state = result["state"].as_str().unwrap_or_default();
                if response.result.is_none() {
                    return Err(failure_of(&response).unwrap_or_else(|| {
                        codes::input(
                            codes::SCHEMA_INVALID,
                            "The scout did not start.",
                            "Call `scout.run` to see why.",
                        )
                    }));
                }
                if state == "working" || state == "needs_sign_in" {
                    let mut shown = json!({
                        "target": name,
                        "state": if state == "working" { "scouting" } else { "needs_sign_in" },
                        "project": shown_project,
                        "added": added,
                        "scout_id": result["scout_id"],
                        "why": result["why"],
                    });
                    if result["scout_id"].is_null() {
                        shown.as_object_mut().map(|map| map.remove("scout_id"));
                    }
                    let mut output = Output::ok(shown).exit(response.exit);
                    output.warnings = warnings;
                    let next = if state == "working" {
                        let mut again = call.input.clone();
                        again.insert("name".to_owned(), json!(name));
                        Next::new(
                            "target.wrap",
                            Json::Object(again),
                            "to go on with the scout from its last finished stage",
                        )
                    } else {
                        response.next.clone().unwrap_or_else(|| {
                            Next::new(
                                "session.login",
                                json!({"target": name}),
                                "the person signs in; then call `target.wrap` again",
                            )
                        })
                    };
                    return Ok(output.then(next));
                }
                continue;
            }
            last = Some(response);
        }
        let Some(report) = last else {
            return Err(codes::input(
                codes::SCHEMA_INVALID,
                "The scout's report was not read.",
                "Call `scout.report` to read it.",
            ));
        };
        let Some(result) = report.result.clone() else {
            return Err(failure_of(&report).unwrap_or_else(|| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "The scout's report was not read.",
                    "Call `scout.report` to read it.",
                )
            }));
        };
        let shown = json!({
            "target": name,
            "state": "scouted",
            "project": shown_project,
            "added": added,
            "scout_id": result["scout_id"],
            "report_hash": result["report_hash"],
            "counts": result.get("counts").cloned().unwrap_or_else(|| json!({})),
            "tried": result["content"]["tried"].get("counts").cloned().unwrap_or_else(|| json!({})),
            "text": result["text"],
        });
        // The report's own next step where it is a task of the build
        // toolset; otherwise the whole report, which says what to look at
        // first.
        let next = match report.next.clone() {
            Some(next) if matches!(next.action.as_str(), "draft.ready" | "session.login") => next,
            _ => Next::new(
                "scout.report",
                json!({"target": name}),
                "to read the whole report: it says what to look at first, and each list is read whole with `part`",
            ),
        };
        let mut output = Output::ok(shown).then(next);
        output.warnings = warnings;
        if report.exit == ExitClass::Failed
            && let Some(failure) = failure_of(&report)
        {
            output = output.failed(failure);
        }
        Ok(output)
    }
);

#[cfg(test)]
mod tests {
    use super::derived_name;

    #[test]
    fn a_name_is_derived_from_the_text_of_the_address_by_its_rule() {
        let cases = [
            ("http://example.test:4010/api", Some("example")),
            ("https://www.orders.example/", Some("orders")),
            ("http://127.0.0.1:4010", Some("host_127_0_0_1")),
            ("http://[::1]:8080/", Some("host_1")),
            ("http://localhost:3000", Some("localhost")),
            ("https://user@my-app.example", Some("my_app")),
            ("/srv/data/example-store.db", Some("example_store")),
            ("C:\\data\\Example.sqlite", Some("example")),
            ("http://9lives.example", Some("t_9lives")),
            (
                "http://a-very-long-host-name-that-goes-on-and-on.example",
                Some("a_very_long_host_name_th"),
            ),
            ("://", None),
            ("", None),
        ];
        for (address, name) in cases {
            assert_eq!(derived_name(address).as_deref(), name, "{address}");
        }
    }
}

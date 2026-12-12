//! Removals (decision 0535): `target.remove` takes a target out of the
//! project and out of what is served, and `secret.remove` takes a stored
//! secret out of the vault's keeping.
//!
//! A removal that takes away nothing a person published, and nothing a
//! sign-in uses, is done for any caller the action's role allows, an agent
//! included. One that does is a person's act, as a publish is: the handler
//! works out what it affects, in words, and an agent's call is handed to
//! the person's page with those words, while a person at a terminal is
//! asked for presence. The person's press runs the handler again with the
//! proof, and it works out what it affects again: what changed between the
//! page and the press is judged as it stands at the press.
//!
//! Every removal is recorded in the audit log of the ledger before anything
//! is taken away, and again once the store and the disk were read back and
//! hold none of it. A removal the first entry cannot be written for takes
//! nothing away.

use std::path::Path;

use a2m_core::{CredentialRef, EffectClass, Failure, Identity, TargetName};
use a2m_ledger::Durability;
use a2m_provider::{CheckedPath, EntryKind};
use serde_json::{Map, Value as Json, json};

use super::build::{TARGETS_FOLDER, off_thread, project, target_folder};
use super::handler;
use super::secrets::reference_of;
use crate::codes;
use crate::dispatch::{Call, Caller, Next, Output};
use crate::kernel::{Kernel, forget_published, published_targets};

/// The name of a target's sign-in file among its drafts.
const AUTH_FILE: &str = "auth.yaml";

/// The most bytes of a target's sign-in file read to see whether it names a
/// secret. A larger one is taken as naming it: the person is asked.
const LARGEST_AUTH_FILE: u64 = 1024 * 1024;

/// Whether the caller holds `role` for `action`, asked of the policy engine
/// as the dispatcher asks about a role, and recorded nowhere.
async fn holds(
    kernel: &Kernel,
    caller: &Caller,
    action: &str,
    role: a2m_policy::Role,
) -> Result<bool, Failure> {
    use a2m_policy::{ActionRef, Answer, Context, Question, Request, Resource};
    let policy = kernel.policy().cloned().ok_or_else(|| {
        codes::busy(
            codes::ENGINE_DEGRADED,
            "The policy engine is not open.",
            "Call `doctor.run` for the fix.",
        )
    })?;
    let name = a2m_policy::ActionName::new(action)?;
    let mut context = Context::plain(caller.principal.workspace, kernel.environment());
    context.caller_is_agent = caller.is_agent;
    let request = Request {
        principal: caller.principal.principal.clone(),
        question: Question::PerformAction,
        resource: Resource::Action(ActionRef { name, needs: role }),
        context,
        run: None,
        diff_hash: None,
    };
    kernel
        .store()?
        .read(move |tx| Ok(policy.would(tx, &request) == Answer::Allow))
        .await
}

/// The names of the tools of a compiled target: its operations, then its
/// pipelines.
fn tool_names(compiled_target: &a2m_core::CompiledTarget) -> Vec<String> {
    compiled_target
        .operations
        .iter()
        .map(|operation| operation.name.to_string())
        .chain(
            compiled_target
                .pipelines
                .iter()
                .map(|pipeline| pipeline.name.to_string()),
        )
        .collect()
}

/// `a`, `b`, and `c`, each in backticks.
fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

impl Kernel {
    /// What a removal named in `input` takes away that a person must
    /// decide, one line each, for the page of the person's act and for the
    /// answer. Empty when it takes away nothing a person published and
    /// nothing a sign-in uses.
    ///
    /// # Errors
    ///
    /// As [`Kernel::target_removal_lines`] and
    /// [`Kernel::secret_removal_lines`].
    pub(crate) async fn removal_lines(
        &self,
        action: &str,
        caller: &Caller,
        input: &Map<String, Json>,
        project: Option<&Path>,
    ) -> Result<Vec<String>, Failure> {
        let text = |name: &str| input.get(name).and_then(Json::as_str).unwrap_or_default();
        if action == "target.remove" {
            let target = TargetName::new(text("target"))?;
            let mut lines = self.target_removal_lines(caller, &target).await?;
            if !lines.is_empty() && project.is_some() {
                lines.push(format!(
                    "Its folder of drafts in the project, `{TARGETS_FOLDER}/{target}`, is removed with every file in it."
                ));
            }
            return Ok(lines);
        }
        let reference = reference_of(text("name"))?;
        self.secret_removal_lines(caller, &reference, project).await
    }

    /// What removing `target` stops: empty when it has no published
    /// version, else what is published and the tools that are no longer
    /// served.
    ///
    /// # Errors
    ///
    /// `policy`/`not_granted` when the target is published and the caller
    /// does not hold the publisher's role: taking a version out of service
    /// is a publisher's, as putting one in is; the store's failures.
    pub(crate) async fn target_removal_lines(
        &self,
        caller: &Caller,
        target: &TargetName,
    ) -> Result<Vec<String>, Failure> {
        let workspace = caller.principal.workspace;
        let named = target.clone();
        let versions = self
            .store()?
            .read(move |tx| {
                if !published_targets(tx, &workspace)?.contains(&named) {
                    return Ok(Vec::new());
                }
                tx.versions().list(&workspace, &named)
            })
            .await?;
        if versions.is_empty() {
            return Ok(Vec::new());
        }
        if !holds(self, caller, "target.remove", a2m_policy::Role::Publisher).await? {
            return Err(codes::policy(
                a2m_policy::NOT_GRANTED,
                format!(
                    "The target `{target}` has published versions, and taking them out of service is a publisher's act; the caller does not hold that role."
                ),
                "Ask a person who publishes this target to remove it, or an administrator for the publisher's role.",
            ));
        }
        let in_force = versions.iter().find(|row| row.current);
        let kept: Vec<String> = versions
            .iter()
            .filter(|row| !row.current)
            .map(|row| row.version.to_string())
            .collect();
        let mut first = format!("The target `{target}` is published");
        match in_force {
            Some(row) => first.push_str(&format!(": version {} is in force", row.version)),
            None => first.push_str(": no version of it is in force"),
        }
        if !kept.is_empty() {
            first.push_str(&format!(", and {} kept", kept.join(", ")));
        }
        first.push('.');
        let mut lines = vec![first];
        if let Some(row) = in_force {
            let compiled_target = self
                .compiled_target_by_hash(target, &row.compiled_target_hash)
                .await?;
            let tools = tool_names(&compiled_target);
            lines.push(format!(
                "Removing it stops serving its {} tools: {}. A run under way keeps the version it started with; no new call of them is taken.",
                tools.len(),
                listed(&tools)
            ));
        }
        lines.push(
            "The published versions stay in the store as records, and none of them is served; a publish of a target of the same name serves its new version."
                .to_owned(),
        );
        Ok(lines)
    }

    /// Which sign-ins use the secret stored under `reference` for the
    /// caller's person: each published version of its target whose sign-in
    /// names it, and the target's drafts in `project` when they name it.
    /// Empty when nothing uses it.
    ///
    /// # Errors
    ///
    /// `input`/`not_found` when nothing is stored under the name for the
    /// caller's person: there is nothing to remove; `busy`/`engine_degraded`
    /// when the vault is not open; the store's failures.
    pub(crate) async fn secret_removal_lines(
        &self,
        caller: &Caller,
        reference: &CredentialRef,
        project: Option<&Path>,
    ) -> Result<Vec<String>, Failure> {
        let credentials = self.inner.credentials.clone().ok_or_else(|| {
            codes::busy(
                codes::ENGINE_DEGRADED,
                "The vault is not open, so no secret can be removed.",
                "Call `doctor.run` for the fix.",
            )
        })?;
        let workspace = caller.principal.workspace;
        let owner = Identity::Person(caller.principal.principal.id);
        if !credentials.holds(&workspace, &owner, reference).await? {
            return Err(nothing_stored(reference));
        }
        // The target a secret belongs to is its name's first part
        // (decision 0248): only that target's sign-in may name it.
        let Some(target) = reference
            .as_str()
            .strip_prefix(CredentialRef::SCHEME)
            .and_then(|path| path.split('/').next())
            .and_then(|first| TargetName::new(first).ok())
        else {
            return Ok(Vec::new());
        };
        let named = target.clone();
        let versions = self
            .store()?
            .read(move |tx| {
                if !published_targets(tx, &workspace)?.contains(&named) {
                    return Ok(Vec::new());
                }
                tx.versions().list(&workspace, &named)
            })
            .await?;
        let mut lines = Vec::new();
        for row in &versions {
            let compiled_target = self
                .compiled_target_by_hash(&target, &row.compiled_target_hash)
                .await?;
            let roles: Vec<String> = compiled_target
                .auth
                .iter()
                .flat_map(|auth| auth.credentials.iter())
                .filter(|used| &used.reference == reference)
                .map(|used| used.role.clone())
                .collect();
            if roles.is_empty() {
                continue;
            }
            lines.push(format!(
                "A sign-in of `{target}` uses it as its {}, in published version {}{}. Removing it stops that sign-in from signing in without a person, until a secret is stored under the name again.",
                listed(&roles),
                row.version,
                if row.current { ", the version in force" } else { "" }
            ));
        }
        if let Some(folder) = project {
            let (folder, named) = (folder.to_path_buf(), target.clone());
            let wanted = reference.as_str().to_owned();
            let in_drafts = off_thread(move || {
                let file = target_folder(&folder, &named)?.join(AUTH_FILE)?;
                if !matches!(file.entry_kind()?, EntryKind::File) {
                    return Ok(false);
                }
                // A file too large to read is taken as naming it.
                let Ok(bytes) = file.read(LARGEST_AUTH_FILE) else {
                    return Ok(true);
                };
                Ok(String::from_utf8_lossy(&bytes).contains(&wanted))
            })
            .await?;
            if in_drafts {
                lines.push(format!(
                    "The drafts of `{target}` name it in `{TARGETS_FOLDER}/{target}/{AUTH_FILE}`: a version published from them cannot sign in without it."
                ));
            }
        }
        Ok(lines)
    }
}

fn nothing_stored(reference: &CredentialRef) -> Failure {
    codes::input(
        codes::NOT_FOUND,
        format!(
            "Nothing is stored under `{}` for this caller's person.",
            reference.as_str()
        ),
        "Name a secret this person stored with `secret.set`; a secret is stored for one person, and only theirs can be removed.",
    )
}

/// Asks for the person before a removal that takes away what a person must
/// decide: an agent's call is handed to the person's page, and the press
/// runs the handler again with the proof; a person at a terminal is asked
/// for presence here. `None` when the removal may go on now.
async fn ask_first(kernel: &Kernel, call: &Call, action: &str) -> Result<Option<Output>, Failure> {
    if call.presence.is_some() {
        return Ok(None);
    }
    let def = kernel.actions().find(action).cloned().ok_or_else(|| {
        codes::input(
            codes::ACTION_NOT_BUILT,
            format!("`{action}` is not in this engine's registry."),
            "Call `action.search` to see which actions are built.",
        )
    })?;
    if call.caller.is_agent {
        let project = (call.project.clone(), call.project_refused.clone());
        return kernel
            .ask_person(&def, &call.caller, call.input.clone(), project)
            .await
            .map(Some);
    }
    kernel
        .presence(&call.caller, &def, EffectClass::Write)
        .await?;
    Ok(None)
}

/// The failure of a removal whose first audit entry could not be written:
/// nothing was taken away.
fn not_recorded(failure: &Failure) -> Failure {
    codes::busy(
        a2m_ledger::codes::STORE_UNAVAILABLE,
        format!(
            "The removal could not be recorded in the audit log first, so nothing was removed: {}",
            failure.message()
        ),
        "Call `doctor.run`: the store may not be able to commit. Then call again.",
    )
}

/// The failure of a removal that was done and whose last audit entry could
/// not be written.
fn done_not_recorded(what: &str) -> Failure {
    codes::busy(
        a2m_ledger::codes::STORE_UNAVAILABLE,
        format!(
            "{what} was removed, and the audit entry that says so could not be written; the entry made before it was."
        ),
        "Call `doctor.run`: the store may not be able to commit.",
    )
}

/// What a target's folder holds, found before anything is removed: each
/// file, and each folder with the folder that holds it and its name, the
/// deepest first, the target's own folder last.
#[derive(Default)]
struct FolderPlan {
    files: Vec<CheckedPath>,
    folders: Vec<(CheckedPath, String)>,
}

fn last_part(path: &CheckedPath) -> String {
    path.relative()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Walks `folder`, which `parent` holds. Refuses, before anything is
/// removed, a link, a device, a file whose bytes are elsewhere, and an
/// entry whose name a path cannot take: none of them is removed, and the
/// folder would not be emptied.
fn walk(parent: &CheckedPath, folder: &CheckedPath, plan: &mut FolderPlan) -> Result<(), Failure> {
    let (entries, left_out) = folder.list()?;
    if left_out > 0 {
        return Err(codes::input(
            codes::PATH_NOT_ALLOWED,
            format!(
                "`{folder}` holds {left_out} entries whose names a path cannot take, or that lead out of the project; nothing was removed."
            ),
            "Remove or rename them by hand, then call again.",
        ));
    }
    for entry in entries {
        match entry.entry_kind()? {
            EntryKind::File => plan.files.push(entry),
            EntryKind::Folder => walk(folder, &entry, plan)?,
            EntryKind::Absent => {}
            _ => {
                return Err(codes::input(
                    codes::PATH_NOT_ALLOWED,
                    format!(
                        "`{entry}` is a link, a device, or a file whose bytes are not on this machine, and is never removed; nothing was removed."
                    ),
                    "Remove it by hand, then call again.",
                ));
            }
        }
    }
    plan.folders.push((parent.clone(), last_part(folder)));
    Ok(())
}

/// The plan for removing `target`'s folder in the project, or `None` when
/// the project has no such folder.
fn plan_folder(project_folder: &Path, target: &TargetName) -> Result<Option<FolderPlan>, Failure> {
    let targets = project(project_folder)?.join(TARGETS_FOLDER)?;
    let folder = target_folder(project_folder, target)?;
    match folder.entry_kind()? {
        EntryKind::Absent => Ok(None),
        EntryKind::Folder => {
            let mut plan = FolderPlan::default();
            walk(&targets, &folder, &mut plan)?;
            Ok(Some(plan))
        }
        _ => Err(codes::input(
            codes::PATH_NOT_ALLOWED,
            format!("`{folder}` is not a folder, and is never removed; nothing was removed."),
            "Remove it by hand, then call again.",
        )),
    }
}

/// Removes what `plan` found: every file, then every folder, the deepest
/// first. A removal that fails stops here and says how far it went; what
/// was removed stays removed, and a call again finishes it.
fn remove_folder(plan: &FolderPlan, target: &TargetName) -> Result<(), Failure> {
    let total = plan.files.len();
    for (done, file) in plan.files.iter().enumerate() {
        file.remove_file().map_err(|failure| {
            codes::busy(
                failure.code().clone(),
                format!(
                    "{done} of the {total} files of the target `{target}` were removed, and `{file}` could not be: {}",
                    failure.message()
                ),
                "Call again to remove what is left; nothing that was removed comes back.",
            )
        })?;
    }
    for (parent, name) in &plan.folders {
        parent
            .folder_handle()
            .and_then(|held| {
                held.remove_empty_folder(name).map_err(|_| {
                    codes::input(
                        codes::PATH_NOT_ALLOWED,
                        format!("The folder `{parent}/{name}` could not be removed."),
                        "Call again to remove what is left.",
                    )
                })
            })
            .map_err(|failure| {
                codes::busy(
                    failure.code().clone(),
                    format!(
                        "Every file of the target `{target}` was removed, and a folder was not: {}",
                        failure.message()
                    ),
                    "Something may have been put in it meanwhile. Call again to remove what is left.",
                )
            })?;
    }
    Ok(())
}

handler!(
    /// `target.remove`: the target's folder of drafts is removed from the
    /// project, and the target from the published targets, so that none of
    /// its tools is served. Its versions stay in the store. A target with
    /// published versions is a person's act (decision 0535).
    target_remove,
    |kernel, call| {
        let target = TargetName::new(call.required("target")?)?;
        let affected = kernel.target_removal_lines(&call.caller, &target).await?;
        if !affected.is_empty()
            && let Some(asked) = ask_first(kernel, &call, "target.remove").await?
        {
            return Ok(asked);
        }
        let workspace = call.caller.principal.workspace;
        // The folder is looked at, and every entry checked, before
        // anything is recorded or removed.
        let plan = match call.project.clone() {
            Some(folder) => {
                let named = target.clone();
                off_thread(move || plan_folder(&folder, &named)).await?
            }
            None => None,
        };
        let named = target.clone();
        let versions = kernel
            .store()?
            .read(move |tx| {
                if !published_targets(tx, &workspace)?.contains(&named) {
                    return Ok(Vec::new());
                }
                tx.versions().list(&workspace, &named)
            })
            .await?;
        let unpublished: Vec<String> = versions.iter().map(|row| row.version.to_string()).collect();
        if plan.is_none() && unpublished.is_empty() {
            return Err(codes::input(
                codes::NOT_FOUND,
                format!(
                    "There is no target named `{target}`: the project holds no folder of it, and it is not published."
                ),
                "Call `target.list` to see the targets, in the project folder that holds the one to remove.",
            ));
        }
        // Recorded first (rule 3): a removal the audit log does not hold
        // takes nothing away.
        let actor = call.caller.principal.principal.id.to_string();
        let asked = json!({
            "state": "removing",
            "folder": plan.is_some(),
            "unpublished": unpublished,
            "affected": affected,
            "by_person": call.presence.is_some(),
        });
        kernel
            .audit(&actor, "target.remove", target.as_str(), &asked.to_string())
            .await
            .map_err(|failure| not_recorded(&failure))?;
        if !unpublished.is_empty() {
            let named = target.clone();
            kernel
                .store()?
                .write(Durability::Synced, move |tx| {
                    forget_published(tx, &workspace, &named)
                })
                .await?;
            kernel.tool_lists_changed();
        }
        if let Some(plan) = plan {
            let named = target.clone();
            off_thread(move || remove_folder(&plan, &named)).await?;
        }
        // Proven after: the store holds the target among no published
        // targets, and the project holds no folder of it.
        let named = target.clone();
        let still_published = kernel
            .store()?
            .read(move |tx| Ok(published_targets(tx, &workspace)?.contains(&named)))
            .await?;
        let folder_left = match call.project.clone() {
            Some(folder) => {
                let named = target.clone();
                off_thread(move || {
                    Ok(!matches!(
                        target_folder(&folder, &named)?.entry_kind()?,
                        EntryKind::Absent
                    ))
                })
                .await?
            }
            None => false,
        };
        if still_published || folder_left {
            return Err(codes::stale(
                codes::REMOVAL_UNDONE,
                format!(
                    "The target `{target}` was removed, and the store or the project holds it again: something published it or wrote its folder meanwhile."
                ),
                "Call `target.list` to see where it stands, and remove it again if it is still wanted gone.",
            ));
        }
        let done = json!({
            "state": "removed",
            "folder": asked["folder"],
            "unpublished": asked["unpublished"],
        });
        kernel
            .audit(&actor, "target.remove", target.as_str(), &done.to_string())
            .await
            .map_err(|_| done_not_recorded(&format!("The target `{target}`")))?;
        Ok(Output::ok(json!({
            "target": target.as_str(),
            "removed": true,
            "folder_removed": asked["folder"],
            "unpublished": asked["unpublished"],
            "affected": affected,
        }))
        .then(Next::new(
            "target.list",
            json!({}),
            "to see the targets that are left",
        )))
    }
);

handler!(
    /// `secret.remove`: the secret stored under a name for the caller's
    /// person is removed. A secret a sign-in uses is a person's act
    /// (decision 0535). Nothing is opened, and no value is read.
    secret_remove,
    |kernel, call| {
        let reference = reference_of(call.required("name")?)?;
        let affected = kernel
            .secret_removal_lines(&call.caller, &reference, call.project.as_deref())
            .await?;
        if !affected.is_empty()
            && let Some(asked) = ask_first(kernel, &call, "secret.remove").await?
        {
            return Ok(asked);
        }
        let credentials = kernel.inner.credentials.clone().ok_or_else(|| {
            codes::busy(
                codes::ENGINE_DEGRADED,
                "The vault is not open, so no secret can be removed.",
                "Call `doctor.run` for the fix.",
            )
        })?;
        let workspace = call.caller.principal.workspace;
        let owner = Identity::Person(call.caller.principal.principal.id);
        let actor = call.caller.principal.principal.id.to_string();
        let asked = json!({
            "state": "removing",
            "affected": affected,
            "by_person": call.presence.is_some(),
        });
        // Recorded first (rule 3).
        kernel
            .audit(
                &actor,
                "secret.remove",
                reference.as_str(),
                &asked.to_string(),
            )
            .await
            .map_err(|failure| not_recorded(&failure))?;
        credentials.remove(&workspace, &owner, &reference).await?;
        // Proven after: the store holds nothing under the name for the
        // person.
        if credentials.holds(&workspace, &owner, &reference).await? {
            return Err(codes::stale(
                codes::REMOVAL_UNDONE,
                format!(
                    "The secret `{}` was removed, and something is stored under its name again: it was stored meanwhile.",
                    reference.as_str()
                ),
                "Remove it again if it is still wanted gone.",
            ));
        }
        kernel
            .audit(
                &actor,
                "secret.remove",
                reference.as_str(),
                &json!({"state": "removed"}).to_string(),
            )
            .await
            .map_err(|_| done_not_recorded(&format!("The secret `{}`", reference.as_str())))?;
        Ok(Output::ok(json!({
            "name": reference.as_str(),
            "removed": true,
            "affected": affected,
        })))
    }
);

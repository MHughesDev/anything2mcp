//! `target.remove` and `secret.remove` (decision 0535): a removal that takes
//! away nothing a person published and nothing a sign-in uses is done for
//! an agent the role allows; one that does waits for the person, who is
//! shown what it takes away; each is in the audit log before anything is
//! removed and again once the store and the disk were read back; a caller
//! without the role, or without the secret, removes nothing; and a removal
//! the audit log cannot hold first takes nothing away.

use a2m_actions::{Caller, CloseReason, ExitClass, FrontDoor, ProjectFolder, Request, Response};
use a2m_core::{CredentialRef, CredentialUse, Identity, Version};
use a2m_policy::{Role, RoleBinding, Subject};
use serde_json::{Value as Json, json};

use super::kernel::engine::{self, ORDER_GET};
use super::kernel::{Options, World};

const USED: &str = "example/service/password";
const UNUSED: &str = "example/other/token";

fn code_of(response: &Response) -> String {
    response
        .error
        .as_ref()
        .unwrap_or_else(|| panic!("no error in {response:?}"))
        .code
        .clone()
}

impl World {
    /// The same call in the project folder `project`.
    async fn in_project(
        &self,
        caller: &Caller,
        project: &std::path::Path,
        action: &str,
        input: Json,
    ) -> Response {
        self.kernel
            .dispatch(
                Request::new(action, input, caller.clone())
                    .in_project_folder(Some(&ProjectFolder::new(project))),
            )
            .await
    }

    /// The details of `action` and the subject of each entry the audit log
    /// holds for it, oldest first.
    async fn removals(&self, action: &'static str) -> Vec<(String, Json)> {
        let workspace = self.caller.principal.workspace();
        self.kernel
            .store()
            .unwrap()
            .read(move |tx| tx.audit().entries(&workspace, 0, 1000))
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| entry.action == action)
            .map(|entry| {
                (
                    entry.subject.clone(),
                    serde_json::from_str(&entry.detail).unwrap(),
                )
            })
            .collect()
    }

    /// Whether `example`'s tools are served.
    async fn serves_example(&self) -> bool {
        self.call("tool.describe", json!({"tool": ORDER_GET}))
            .await
            .ok
    }

    /// Whether the person holds a secret under `name`, asked of the store
    /// and not of the action under test.
    async fn holds_secret(&self, name: &str) -> bool {
        let reference = CredentialRef::new(&format!("vault://{name}")).unwrap();
        self.kernel
            .inner
            .credentials
            .clone()
            .unwrap()
            .holds(
                &self.caller.principal.workspace(),
                &Identity::Person(self.caller.principal.principal().id),
                &reference,
            )
            .await
            .unwrap()
    }

    /// Publishes version 2.0.0 of `example`, whose sign-in uses the secret
    /// `USED` as its `password`.
    async fn publish_with_sign_in(&self) {
        let mut compiled_target = engine::compiled_target(&self.app.url(""));
        compiled_target.header.version = Version::new(2, 0, 0);
        compiled_target.auth[0].credentials.push(CredentialUse {
            role: "password".to_owned(),
            reference: CredentialRef::new(&format!("vault://{USED}")).unwrap(),
        });
        self.kernel
            .publish_compiled_target(&compiled_target)
            .await
            .unwrap();
    }

    /// A target of the project with drafts in nested folders, as `target.add`
    /// and `draft.write` leave one.
    fn draft_target(project: &std::path::Path, name: &str, auth: &str) {
        let folder = project.join("targets").join(name);
        std::fs::create_dir_all(folder.join("operations").join("held")).unwrap();
        std::fs::write(folder.join("target.yaml"), format!("name: {name}\n")).unwrap();
        std::fs::write(folder.join("operations/stock_get.yaml"), "name: x\n").unwrap();
        std::fs::write(folder.join("operations/held/note.yaml"), "name: y\n").unwrap();
        if !auth.is_empty() {
            std::fs::write(folder.join("auth.yaml"), auth).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unpublished_target_is_removed_for_an_agent_and_the_audit_holds_the_removal() {
    let world = World::ready().await;
    let project = world.project("project");
    World::draft_target(&project, "drafted", "");

    let removed = world
        .in_project(
            &world.caller,
            &project,
            "target.remove",
            json!({"target": "drafted"}),
        )
        .await;
    assert!(removed.ok, "{removed:?}");
    let result = removed.result.unwrap();
    assert_eq!(result["removed"], true);
    assert_eq!(result["folder_removed"], true);
    assert_eq!(result["unpublished"], json!([]));
    assert_eq!(result["affected"], json!([]));
    // The disk holds no folder of it, and the other target is untouched.
    assert!(!project.join("targets/drafted").exists());
    assert!(project.join("targets").is_dir());
    assert!(world.serves_example().await);

    // Recorded before and after, by the agent's person.
    let entries = world.removals("target.remove").await;
    let states: Vec<&Json> = entries.iter().map(|(_, detail)| &detail["state"]).collect();
    assert_eq!(states, [&json!("removing"), &json!("removed")]);
    assert!(entries.iter().all(|(subject, _)| subject == "drafted"));
    assert_eq!(entries[0].1["by_person"], false);

    // Again: there is nothing of that name.
    let again = world
        .in_project(
            &world.caller,
            &project,
            "target.remove",
            json!({"target": "drafted"}),
        )
        .await;
    assert_eq!(code_of(&again), "not_found", "{again:?}");
    assert_eq!(world.removals("target.remove").await.len(), 2);
    world.kernel.close(CloseReason::Asked).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn removing_a_published_target_waits_for_the_person_and_then_serves_none_of_its_tools() {
    let world = World::ready().await;
    let project = world.project("project");
    World::draft_target(&project, "example", "");

    // A person who does not answer the presence prompt removes nothing.
    *world.surface.person_present.lock().unwrap() = false;
    let unanswered = world
        .in_project(
            &world.person(),
            &project,
            "target.remove",
            json!({"target": "example"}),
        )
        .await;
    assert_eq!(code_of(&unanswered), "presence_required", "{unanswered:?}");
    *world.surface.person_present.lock().unwrap() = true;

    // An agent where the engine has no page: a person's act it cannot ask
    // for, refused, and nothing removed.
    let no_page = world
        .in_project(
            &world.caller,
            &project,
            "target.remove",
            json!({"target": "example"}),
        )
        .await;
    assert_eq!(code_of(&no_page), "person_required", "{no_page:?}");

    // With a page: the agent is told to wait for the person, and the page
    // says what stops.
    *world.surface.pages.lock().unwrap() = true;
    let asked = world
        .in_project(
            &world.caller,
            &project,
            "target.remove",
            json!({"target": "example"}),
        )
        .await;
    assert_eq!(asked.exit, ExitClass::PersonNeeded, "{asked:?}");
    assert_eq!(asked.result.as_ref().unwrap()["state"], "needs_person");
    let page = world.surface.acts.lock().unwrap().last().unwrap().clone();
    assert_eq!(page.action.as_str(), "target.remove");
    let lines = page.details.join("\n");
    assert!(
        lines.contains("The target `example` is published: version 1.0.0 is in force"),
        "{lines}"
    );
    assert!(lines.contains(ORDER_GET), "{lines}");
    assert!(lines.contains("targets/example"), "{lines}");
    // Nothing was removed, and nothing recorded, while it waits.
    assert!(world.serves_example().await);
    assert!(project.join("targets/example/target.yaml").exists());
    assert!(world.removals("target.remove").await.is_empty());

    // The person presses: the target is gone from the store and the disk.
    let pressed = world.press_newest_act().await;
    assert!(pressed.ok, "{pressed:?}");
    let result = pressed.result.unwrap();
    assert_eq!(result["unpublished"], json!(["1.0.0"]));
    assert_eq!(result["folder_removed"], true);
    assert!(!world.serves_example().await);
    assert!(!project.join("targets/example").exists());
    let listed = world.ok("target.list", json!({})).await;
    assert_eq!(listed["targets"], json!([]), "{listed}");
    let entries = world.removals("target.remove").await;
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(entries[0].1["state"], "removing");
    assert_eq!(entries[0].1["by_person"], true);
    assert_eq!(entries[0].1["unpublished"], json!(["1.0.0"]));
    assert_eq!(entries[1].1["state"], "removed");
    // The version stays in the store as a record.
    let workspace = world.caller.principal.workspace();
    let kept = world
        .kernel
        .store()
        .unwrap()
        .read(move |tx| tx.versions().list(&workspace, &"example".parse().unwrap()))
        .await
        .unwrap();
    assert_eq!(kept.len(), 1);
    world.kernel.close(CloseReason::Asked).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_secret_a_sign_in_uses_waits_for_the_person_and_one_nothing_uses_is_removed() {
    let world = World::ready().await;
    world.publish_with_sign_in().await;
    let project = world.project("project");
    World::draft_target(
        &project,
        "example",
        &format!("- surfaces: [secure]\n  credentials:\n    password: vault://{USED}\n"),
    );
    for name in [USED, UNUSED] {
        let stored = world
            .as_person(
                "secret.set",
                json!({"name": name, "value": "secret-for-tests-removal"}),
            )
            .await;
        assert!(stored.ok, "{stored:?}");
    }

    // Nothing uses the other one: the agent removes it, and it is gone.
    let removed = world.call("secret.remove", json!({"name": UNUSED})).await;
    assert!(removed.ok, "{removed:?}");
    assert_eq!(removed.result.as_ref().unwrap()["affected"], json!([]));
    assert!(!world.holds_secret(UNUSED).await);
    let again = world.call("secret.remove", json!({"name": UNUSED})).await;
    assert_eq!(code_of(&again), "not_found", "{again:?}");

    // The one a sign-in uses waits for the person, and the page names the
    // published version and the drafts that use it.
    *world.surface.pages.lock().unwrap() = true;
    let asked = world
        .in_project(
            &world.caller,
            &project,
            "secret.remove",
            json!({"name": USED}),
        )
        .await;
    assert_eq!(asked.exit, ExitClass::PersonNeeded, "{asked:?}");
    let page = world.surface.acts.lock().unwrap().last().unwrap().clone();
    let lines = page.details.join("\n");
    assert!(
        lines.contains(
            "uses it as its `password`, in published version 2.0.0, the version in force"
        ),
        "{lines}"
    );
    assert!(lines.contains("targets/example/auth.yaml"), "{lines}");
    assert!(world.holds_secret(USED).await);
    // No value is anywhere in what the agent or the page is given.
    assert!(!format!("{asked:?}{page:?}").contains("secret-for-tests-removal"));

    let pressed = world.press_newest_act().await;
    assert!(pressed.ok, "{pressed:?}");
    assert!(!world.holds_secret(USED).await);
    let entries = world.removals("secret.remove").await;
    let shown: Vec<(&str, &Json)> = entries
        .iter()
        .map(|(subject, detail)| (subject.as_str(), &detail["state"]))
        .collect();
    let (unused, used) = (format!("vault://{UNUSED}"), format!("vault://{USED}"));
    assert_eq!(
        shown,
        [
            (unused.as_str(), &json!("removing")),
            (unused.as_str(), &json!("removed")),
            (used.as_str(), &json!("removing")),
            (used.as_str(), &json!("removed")),
        ]
    );
    assert_eq!(entries[2].1["by_person"], true);
    world.kernel.close(CloseReason::Asked).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_caller_removes_nothing_its_role_or_its_person_does_not_hold() {
    let world = World::ready().await;
    let stored = world
        .as_person(
            "secret.set",
            json!({"name": UNUSED, "value": "secret-for-tests-removal"}),
        )
        .await;
    assert!(stored.ok, "{stored:?}");
    // Everyone in the workspace builds, and no more.
    world
        .publish(|layers| {
            layers.roles.push(RoleBinding {
                who: Subject::Anyone,
                role: Role::Builder,
            });
        })
        .await;
    let builder = Caller::new(world.stranger().principal, FrontDoor::Mcp, true);

    // A secret is an administrator's to remove, as to store.
    let secret = world
        .call_as(&builder, "secret.remove", json!({"name": UNUSED}))
        .await;
    assert_eq!(code_of(&secret), "not_granted", "{secret:?}");
    // A published target is a publisher's to take out of service.
    let target = world
        .call_as(&builder, "target.remove", json!({"target": "example"}))
        .await;
    assert_eq!(code_of(&target), "not_granted", "{target:?}");
    assert!(world.serves_example().await);

    // An administrator who is another person removes only their own
    // secrets: the person's is not found for them.
    world
        .publish(|layers| {
            layers.roles.push(RoleBinding {
                who: Subject::Anyone,
                role: Role::Admin,
            });
        })
        .await;
    let other = world
        .call_as(&world.stranger(), "secret.remove", json!({"name": UNUSED}))
        .await;
    assert_eq!(code_of(&other), "not_found", "{other:?}");
    assert!(world.holds_secret(UNUSED).await);
    assert!(world.removals("secret.remove").await.is_empty());
    assert!(world.removals("target.remove").await.is_empty());
    world.kernel.close(CloseReason::Asked).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removal_the_audit_log_cannot_hold_first_takes_nothing_away() {
    let world = World::ready_with(Options::on_disk()).await;
    let project = world.project("project");
    World::draft_target(&project, "example", "");

    // Another program holds the database's write lock: no audit entry can
    // be written.
    let file = a2m_actions::Paths::under(world.folder.path())
        .store
        .join(a2m_ledger::DATABASE_FILE_NAME);
    let other = rusqlite::Connection::open(&file).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let refused = world
        .in_project(
            &world.person(),
            &project,
            "target.remove",
            json!({"target": "example"}),
        )
        .await;
    // Refused before anything is taken away, whichever write it met first.
    assert!(!refused.ok, "{refused:?}");
    drop(other);
    assert!(world.serves_example().await);
    assert!(
        project
            .join("targets/example/operations/stock_get.yaml")
            .exists()
    );
    assert!(world.removals("target.remove").await.is_empty());

    // A link in the target's folder is never removed, and stops the whole
    // removal before anything is recorded.
    #[cfg(unix)]
    {
        let folder = project.join("targets/example");
        std::os::unix::fs::symlink(
            folder.join("target.yaml"),
            folder.join("operations/link.yaml"),
        )
        .unwrap();
        let linked = world
            .in_project(
                &world.person(),
                &project,
                "target.remove",
                json!({"target": "example"}),
            )
            .await;
        assert_eq!(code_of(&linked), "path_not_allowed", "{linked:?}");
        assert!(world.serves_example().await);
        assert!(folder.join("operations/stock_get.yaml").exists());
        assert!(world.removals("target.remove").await.is_empty());
        std::fs::remove_file(folder.join("operations/link.yaml")).unwrap();
    }

    // With the store free, the person's call removes it.
    let removed = world
        .in_project(
            &world.person(),
            &project,
            "target.remove",
            json!({"target": "example"}),
        )
        .await;
    assert!(removed.ok, "{removed:?}");
    assert!(!world.serves_example().await);
    assert!(!project.join("targets/example").exists());
    world.kernel.close(CloseReason::Asked).await;
}

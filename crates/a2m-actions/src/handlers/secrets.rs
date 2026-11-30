//! `secret.request` (decision 0496, point 4): a secret is typed by its
//! person on the engine's own page, never handed over by an agent.
//!
//! The action takes a secret's name and no value. It asks the caller's
//! person for `secret.set` of that name as a person's act (decision 0163):
//! the page shows the name, where it is sealed, and one field for the
//! value, as a sign-in's page asks for a credential (decision 0205). What
//! the person types goes with their press to `secret.set`, which seals it
//! for them alone; it is registered with the redactor first, and no action
//! reads it back. The agent is told `needs_person` and the page's link.

use a2m_core::{CredentialRef, Failure, Identity, TargetName};
use serde_json::{Map, Value as Json, json};

use super::handler;
use crate::acts::AskedSecret;
use crate::codes;
use crate::dispatch::Caller;
use crate::kernel::Kernel;

/// The role the page's one field has: the value of the secret named.
pub(crate) const SECRET_ROLE: &str = "secret";

/// The secret's full name: `name` as given when it starts with the
/// target's own name and `/`, else `name` under the target.
fn full_name(target: &TargetName, name: &str) -> String {
    if name.starts_with(&format!("{target}/")) {
        name.to_owned()
    } else {
        format!("{target}/{name}")
    }
}

/// The vault reference of a secret's name.
pub(crate) fn reference_of(name: &str) -> Result<CredentialRef, Failure> {
    CredentialRef::new(&format!("{}{name}", CredentialRef::SCHEME)).map_err(|_| {
        codes::input(
            codes::SCHEMA_INVALID,
            "The name of a secret is one to four parts joined by `/`, each of lowercase letters, digits, `_`, `-`, and `.`.",
            "Choose a name such as `example/service/password`.",
        )
    })
}

impl Kernel {
    /// What the page of a `secret.set` asked for by `secret.request` shows,
    /// and the one secret it asks for: the value of the name in `input`,
    /// with whether one is stored there already.
    pub(crate) async fn secret_lines(
        &self,
        caller: &Caller,
        input: &Map<String, Json>,
    ) -> Result<(Vec<String>, Vec<AskedSecret>), Failure> {
        let name = input.get("name").and_then(Json::as_str).unwrap_or_default();
        let reference = reference_of(name)?;
        let person = caller.principal.person().ok_or_else(|| {
            codes::policy(
                codes::PERSON_REQUIRED,
                "A secret is typed by a person, and this caller acts for no person.",
                "Ask the person to store it themselves with `anything2mcp secret set <name> --stdin`.",
            )
        })?;
        let credentials = self.inner.credentials.clone().ok_or_else(|| {
            codes::busy(
                codes::ENGINE_DEGRADED,
                "The vault is not open, so no secret can be stored.",
                "Call `doctor.run` for the fix.",
            )
        })?;
        let stored = credentials
            .holds(
                &caller.principal.workspace,
                &Identity::Person(person),
                &reference,
            )
            .await?;
        let mut details = vec![format!(
            "Type the secret named {name} below. It is sealed in this machine's vault under {}, for you alone, and the sign-ins that name it use it from then on. No program is shown it, and nothing reads it back.",
            reference.as_str()
        )];
        if stored {
            details.push(
                "Something is stored under this name already: what you type replaces it."
                    .to_owned(),
            );
        }
        details.push(
            "A program asked for this page. Carry it out only if you expect to be asked for this secret now."
                .to_owned(),
        );
        Ok((
            details,
            vec![AskedSecret {
                role: SECRET_ROLE.to_owned(),
                reference: reference.as_str().to_owned(),
                stored: false,
            }],
        ))
    }
}

handler!(
    /// `secret.request`: asks the caller's person to type a named secret on
    /// the engine's page, as `secret.set` of that name, a person's act.
    /// Takes no value, and gives back none.
    secret_request,
    |kernel, call| {
        let target = TargetName::new(call.required("target")?)?;
        let name = full_name(&target, call.required("name")?);
        // A name that is no vault reference is refused before anyone is
        // asked.
        reference_of(&name)?;
        if call.caller.principal.person().is_none() {
            return Err(codes::policy(
                codes::PERSON_REQUIRED,
                "A secret is typed by a person, and this caller acts for no person.",
                "Ask the person to store it themselves with `anything2mcp secret set <name> --stdin`.",
            ));
        }
        let def = kernel
            .actions()
            .get(&"secret.set".parse()?)
            .cloned()
            .ok_or_else(|| {
                codes::input(
                    codes::ACTION_NOT_BUILT,
                    "`secret.set` is not in this engine's registry.",
                    "Call `action.search` to see which actions are built.",
                )
            })?;
        let mut input = Map::new();
        input.insert("name".to_owned(), json!(name));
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

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::full_name;
    use a2m_core::TargetName;

    #[test]
    fn a_name_is_taken_under_its_target_unless_it_starts_with_it() {
        let target = TargetName::new("example").unwrap();
        assert_eq!(
            full_name(&target, "example/service/password"),
            "example/service/password"
        );
        assert_eq!(
            full_name(&target, "service/password"),
            "example/service/password"
        );
        assert_eq!(full_name(&target, "examples/x"), "example/examples/x");
    }
}

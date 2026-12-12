//! The first-party packs. This file is the only place in the workspace
//! where a pack is named, and nothing is done with a pack here but join
//! its crates and hand it to the registry builder.
//!
//! Which packs are compiled in is a build feature of this crate, one for
//! each pack (`pack-web`, `pack-http`, and so on), all on in the default
//! build, `full` (decision 0509). A pack this build was made without is
//! named in [`PACKS`] all the same, so that a target or a setting that
//! names it is refused as `pack_not_built`, with the feature that brings
//! it, never as a name nobody knows.
//!
//! Whether a pack that is compiled in is enabled is the setting
//! `packs.enabled`, every pack of the build by default, and
//! `providers.disabled`, the form of release 0.1.0, from which the
//! settings give the registry builder the packs switched off: such a pack
//! is listed as not enabled and registers nothing (decision 0509).
//!
//! The desktop pack reads on Linux only so far; on other systems its driver
//! stops by name. Plug-ins found on the machine are not looked for.

use a2m_actions::Settings;
use a2m_actions::settings::Layer;
use a2m_core::{Failure, SurfaceKind};
#[cfg(any(
    feature = "pack-web",
    feature = "pack-http",
    feature = "pack-data",
    feature = "pack-desktop"
))]
use a2m_provider::Pack;
use a2m_provider::RegistryBuilder;

use crate::codes;

/// One first-party pack as this crate knows it whether or not it is built:
/// the build feature that compiles it in, the providers it registers, and
/// the surface kinds they serve.
pub(crate) struct KnownPack {
    /// The build feature of this crate that compiles the pack in.
    pub(crate) feature: &'static str,
    /// The names its manifests give their providers.
    pub(crate) providers: &'static [&'static str],
    /// The surface kinds its providers register, in a build with every
    /// optional part of the pack.
    pub(crate) surface_kinds: &'static [&'static str],
    /// The folders of a target its file kinds keep their files in.
    pub(crate) folders: &'static [&'static str],
    /// Whether this build has it.
    pub(crate) built: bool,
}

/// Every first-party pack, built or not. A test of the full build holds
/// this table to the packs' own manifests.
pub(crate) const PACKS: &[KnownPack] = &[
    KnownPack {
        feature: "pack-web",
        providers: &["web", "web_probe"],
        surface_kinds: &["web"],
        folders: &["screens", "page_requests"],
        built: cfg!(feature = "pack-web"),
    },
    KnownPack {
        feature: "pack-http",
        providers: &["http"],
        surface_kinds: &["http"],
        folders: &["endpoints", "descriptions"],
        built: cfg!(feature = "pack-http"),
    },
    KnownPack {
        feature: "pack-mcp",
        providers: &["mcp"],
        surface_kinds: &["mcp"],
        folders: &["mappings", "screens"],
        built: cfg!(feature = "pack-mcp"),
    },
    KnownPack {
        feature: "pack-command",
        providers: &["command"],
        surface_kinds: &["program"],
        folders: &["commands"],
        built: cfg!(feature = "pack-command"),
    },
    KnownPack {
        feature: "pack-data",
        providers: &["data"],
        surface_kinds: &["database", "database_server"],
        folders: &["statements"],
        built: cfg!(feature = "pack-data"),
    },
    KnownPack {
        feature: "pack-file",
        providers: &["file"],
        surface_kinds: &["file"],
        folders: &["folders", "logs", "documents"],
        built: cfg!(feature = "pack-file"),
    },
    KnownPack {
        feature: "pack-stream",
        providers: &["stream"],
        surface_kinds: &["broker"],
        folders: &["channels", "schemas"],
        built: cfg!(feature = "pack-stream"),
    },
    KnownPack {
        feature: "pack-device",
        providers: &["device", "device_firmware"],
        surface_kinds: &["device_link"],
        folders: &["registers"],
        built: cfg!(feature = "pack-device"),
    },
    KnownPack {
        feature: "pack-desktop",
        providers: &["desktop"],
        surface_kinds: &["desktop"],
        folders: &["screens"],
        built: cfg!(feature = "pack-desktop"),
    },
];

/// The pack this build was made without that registers the provider
/// `provider`, if one does.
fn not_built_provider(provider: &str) -> Option<&'static KnownPack> {
    PACKS
        .iter()
        .find(|pack| !pack.built && pack.providers.contains(&provider))
}

fn refusal(provider: &str, pack: &KnownPack, place: &str) -> Failure {
    codes::row::PACK_NOT_BUILT.failure(
        format!(
            "{place} names the pack `{provider}`, and this build has no `{provider}`: it was built without the feature `{}`.",
            pack.feature
        ),
        format!(
            "Use the full build of Anything2MCP, which has every pack, or a build with the feature `{}`; or take `{provider}` out of {place}.",
            pack.feature
        ),
    )
}

/// The setting of the first-party packs switched on (decision 0509).
const PACKS_ENABLED: &str = "packs.enabled";

/// Whether `name` is the name of a first-party pack, built or not.
pub(crate) fn is_pack(name: &str) -> bool {
    PACKS.iter().any(|pack| pack.providers.contains(&name))
}

/// The refusal of a name in `packs.enabled` that is no first-party pack.
fn unknown_pack(name: &str, entry: &a2m_actions::settings::Entry) -> Failure {
    let known: Vec<String> = PACKS
        .iter()
        .flat_map(|pack| pack.providers.iter())
        .map(|name| format!("`{name}`"))
        .collect();
    Failure::new(
        a2m_core::FailureClass::Input,
        a2m_actions::codes::SETTINGS_INVALID,
        format!(
            "{}: `{PACKS_ENABLED}` names `{}`, which is no pack of Anything2MCP.",
            entry.origin,
            name.chars().take(64).collect::<String>().escape_default()
        ),
        format!(
            "Name only packs in `{PACKS_ENABLED}`: {}. `anything2mcp setup` writes the setting.",
            known.join(", ")
        ),
    )
}

/// Refuses settings that name a pack this build was made without: a list
/// of packs that names it, a mode given to it, or a group of its own
/// settings. Defaults are not read: only what a person wrote.
pub(crate) fn check_settings(settings: &Settings) -> Result<(), Failure> {
    for (key, entry) in settings.entries() {
        if entry.layer == Layer::Default {
            continue;
        }
        let named: Vec<String> = if matches!(
            key,
            PACKS_ENABLED | "providers.disabled" | "providers.enabled"
        ) {
            settings.list(key)
        } else if key.starts_with("providers.mode.") {
            settings.text(key).map(str::to_owned).into_iter().collect()
        } else {
            Vec::new()
        };
        for provider in named {
            if let Some(pack) = not_built_provider(&provider) {
                return Err(refusal(&provider, pack, &format!("`{key}`")));
            }
            if key == PACKS_ENABLED && !is_pack(&provider) {
                return Err(unknown_pack(&provider, entry));
            }
        }
    }
    Ok(())
}

/// The refusal of a setting in the group of a pack this build was made
/// without, `packs.<pack>.<key>`, among the problems the settings loader
/// found: the loader knows no such group, because the pack's manifest is
/// not in the build, and would call the key unknown.
pub(crate) fn group_not_built(problems: &[Failure]) -> Option<Failure> {
    problems.iter().find_map(|problem| {
        if *problem.code() != a2m_actions::codes::SETTINGS_INVALID {
            return None;
        }
        PACKS.iter().filter(|pack| !pack.built).find_map(|pack| {
            pack.providers.iter().find_map(|provider| {
                let group = format!("`packs.{provider}.");
                problem.message().find(&group).map(|at| {
                    let key: String = problem.message()[at + 1..]
                        .chars()
                        .take_while(|c| *c != '`')
                        .collect();
                    refusal(provider, pack, &format!("`{key}`"))
                })
            })
        })
    })
}

/// States to the registry builder every pack this build was made without,
/// with the surface kinds it would serve and the folders of its files.
fn state_not_built(builder: &mut RegistryBuilder) {
    for pack in PACKS.iter().filter(|pack| !pack.built) {
        let kinds: Vec<SurfaceKind> = pack
            .surface_kinds
            .iter()
            .filter_map(|kind| SurfaceKind::new(kind).ok())
            .collect();
        if let Some(provider) = pack.providers.first() {
            builder.not_built(provider, &kinds, pack.folders);
        }
    }
}

/// One first-party pack: its manifest, whose `[[settings]]` are the schema
/// of its settings group, and the one call that hands it to the registry.
pub(crate) struct FirstParty {
    pub(crate) manifest: &'static str,
    pub(crate) add: Box<dyn Fn(&mut RegistryBuilder)>,
}

#[cfg(any(
    feature = "pack-web",
    feature = "pack-http",
    feature = "pack-mcp",
    feature = "pack-command",
    feature = "pack-data",
    feature = "pack-file",
    feature = "pack-stream",
    feature = "pack-device",
    feature = "pack-desktop"
))]
fn one(manifest: &'static str, add: impl Fn(&mut RegistryBuilder) + 'static) -> FirstParty {
    FirstParty {
        manifest,
        add: Box::new(add),
    }
}

/// Every first-party pack of this build, in the order they are registered.
#[allow(
    clippy::vec_init_then_push,
    unused_mut,
    reason = "each push is a pack a build feature may leave out"
)]
pub(crate) fn first_party() -> Vec<FirstParty> {
    let mut packs = Vec::new();
    #[cfg(feature = "pack-web")]
    {
        // The web pack has two crates that drive one set of browsers. The
        // handle on them is made once here and given to both: the
        // interface driver, and the probe that only observes.
        let browsers = a2m_pack_web_browser::SharedBrowsers::default();
        let (for_ui, for_probe) = (browsers.clone(), browsers.clone());
        packs.push(one(
            a2m_pack_web_ui::pack(browsers.clone()).manifest(),
            move |builder| {
                a2m_pack_web_ui::add_to(builder, for_ui.clone());
            },
        ));
        packs.push(one(
            a2m_pack_web_probe::pack(browsers).manifest(),
            move |builder| {
                a2m_pack_web_probe::add_to(builder, for_probe.clone());
            },
        ));
    }
    #[cfg(feature = "pack-http")]
    packs.push(one(
        a2m_pack_http::HttpPack.manifest(),
        a2m_pack_http::add_to,
    ));
    #[cfg(feature = "pack-mcp")]
    packs.push(one(a2m_pack_mcp::MANIFEST, |builder| {
        builder.add_pack(&a2m_pack_mcp::pack());
    }));
    #[cfg(feature = "pack-command")]
    packs.push(one(a2m_pack_command::MANIFEST, a2m_pack_command::register));
    #[cfg(feature = "pack-data")]
    packs.push(one(a2m_pack_data::pack().manifest(), |builder| {
        builder.add_pack(&a2m_pack_data::pack());
    }));
    #[cfg(feature = "pack-file")]
    packs.push(one(a2m_pack_file::MANIFEST, |builder| {
        builder.add_pack(&a2m_pack_file::pack());
    }));
    #[cfg(feature = "pack-stream")]
    packs.push(one(a2m_pack_stream::MANIFEST, a2m_pack_stream::register));
    #[cfg(feature = "pack-device")]
    packs.push(one(a2m_pack_device::MANIFEST, a2m_pack_device::add_to));
    #[cfg(feature = "pack-desktop")]
    packs.push(one(
        a2m_pack_desktop::pack().manifest(),
        a2m_pack_desktop::add_to,
    ));
    packs
}

/// Hands every first-party pack of this build to the registry builder, and
/// states each it was made without.
pub(crate) fn fill(builder: &mut RegistryBuilder) {
    for pack in first_party() {
        (pack.add)(builder);
    }
    state_not_built(builder);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use a2m_core::NoSecrets;
    use a2m_logs::{LogLevel, LogsAndTraces, SystemClock};
    use a2m_provider::{HostServices, Roots, Supervisor, SupervisorLimits};

    use super::{PACKS, first_party};

    fn host() -> HostServices {
        HostServices {
            supervisor: Supervisor::new(SupervisorLimits::default()),
            roots: Roots::none(),
            redact: Arc::new(NoSecrets),
            logs_and_traces: LogsAndTraces::in_memory(
                LogLevel::Error,
                Arc::new(NoSecrets),
                Arc::new(SystemClock::new()),
            ),
        }
    }

    /// Whether a field's name says it holds a secret's value: one of its
    /// parts, split at `_` and `-`, is a word for one.
    fn names_a_secret(name: &str) -> bool {
        const WORDS: &[&str] = &[
            "password",
            "passwd",
            "passphrase",
            "token",
            "secret",
            "key",
            "apikey",
            "credential",
            "credentials",
            "cookie",
        ];
        name.to_lowercase()
            .split(['_', '-'])
            .any(|part| WORDS.contains(&part))
    }

    /// Every property an object schema names, at any depth, with its
    /// schema.
    fn properties(schema: &serde_json::Value, out: &mut Vec<(String, serde_json::Value)>) {
        if let Some(map) = schema
            .get("properties")
            .and_then(serde_json::Value::as_object)
        {
            for (name, inner) in map {
                out.push((name.clone(), inner.clone()));
                properties(inner, out);
            }
        }
        for nested in ["items", "additionalProperties"] {
            if let Some(inner) = schema.get(nested).filter(|inner| inner.is_object()) {
                properties(inner, out);
            }
        }
    }

    /// No pack takes a secret's value as an input (package AF12, decision
    /// 0496, point 4): no setting of a pack's own group, no free-text field
    /// of a surface kind that `target.add` takes as `fields`, and no
    /// free-text input of an action a pack adds is named for a secret, and
    /// none is typed as one. A secret
    /// is a vault reference the person fills on the engine's page, never a
    /// value a caller hands over.
    #[test]
    fn no_pack_takes_a_secrets_value_as_a_setting_a_surface_field_or_an_action_input() {
        let mut builder =
            a2m_provider::RegistryBuilder::new(a2m_provider::ProviderSettings::default(), host());
        let mut found = Vec::new();
        for pack in first_party() {
            let manifest = a2m_provider::Manifest::parse(pack.manifest).unwrap();
            for setting in &manifest.settings {
                if names_a_secret(&setting.key) {
                    found.push(format!(
                        "the setting `packs.{}.{}`",
                        manifest.provider.name, setting.key
                    ));
                }
            }
            (pack.add)(&mut builder);
        }
        let (registry, _) = builder.build();
        let set = registry.compiler_set();
        let mut inputs: Vec<(String, serde_json::Value)> = Vec::new();
        for kind in set.surface_kinds() {
            let mut named = Vec::new();
            properties(&set.surface_fields(kind).unwrap().to_json(), &mut named);
            inputs.extend(named.into_iter().map(|(name, schema)| {
                (format!("the field `{name}` of `{kind}` surfaces"), schema)
            }));
        }
        for action in registry.actions() {
            let (handler, _) = registry.action(action).unwrap();
            let mut named = Vec::new();
            properties(&handler.input_schema().to_json(), &mut named);
            inputs.extend(
                named
                    .into_iter()
                    .map(|(name, schema)| (format!("the input `{name}` of `{action}`"), schema)),
            );
        }
        // Every surface kind lists at least its address key; a build with
        // no pack has none.
        assert_eq!(
            inputs.is_empty(),
            set.surface_kinds().next().is_none(),
            "a pack's fields were not read"
        );
        for (place, schema) in inputs {
            let name = place.split('`').nth(1).unwrap_or_default();
            let typed = ["format", "x-secret", "writeOnly"].iter().any(|key| {
                schema.get(*key).is_some_and(|value| {
                    value == &serde_json::json!(true)
                        || value.as_str().is_some_and(|word| {
                            ["password", "secret", "credential"].contains(&word)
                        })
                })
            });
            // A field of a closed list of words, a number, or true or false
            // cannot carry a secret's value, whatever its name; free text
            // can.
            let free_text = schema.get("enum").is_none()
                && schema.get("const").is_none()
                && schema.get("type").is_none_or(|ty| {
                    ty == "string"
                        || ty
                            .as_array()
                            .is_some_and(|types| types.contains(&serde_json::json!("string")))
                });
            if (names_a_secret(name) && free_text) || typed {
                found.push(place);
            }
        }
        assert!(
            found.is_empty(),
            "these take a secret's value; make each a vault reference the person fills on the engine's page: {found:?}"
        );
    }

    /// The table of packs says what the packs' own manifests say: each
    /// built pack's providers are named under its feature, and the surface
    /// kinds each registers are listed there. So a slim build refuses by
    /// the right pack's name.
    #[test]
    fn the_table_of_packs_holds_to_the_manifests_of_the_built_packs() {
        let mut seen = Vec::new();
        for pack in first_party() {
            let manifest = a2m_provider::Manifest::parse(pack.manifest).unwrap();
            let name = manifest.provider.name.as_str().to_owned();
            let known = PACKS
                .iter()
                .find(|known| known.providers.contains(&name.as_str()))
                .unwrap_or_else(|| panic!("`{name}` is not in the table of packs"));
            assert!(known.built, "`{name}` is built and the table says not");
            for kind in &manifest.surface_kinds {
                assert!(
                    known.surface_kinds.contains(&kind.name.as_str()),
                    "`{name}` registers `{}`, which the table does not list",
                    kind.name
                );
            }
            seen.push(known.feature);
        }
        // And each folder a built pack's file kinds keep their files in.
        let mut builder =
            a2m_provider::RegistryBuilder::new(a2m_provider::ProviderSettings::default(), host());
        for pack in first_party() {
            (pack.add)(&mut builder);
        }
        let (registry, _) = builder.build();
        let set = registry.compiler_set();
        for (folder, kind) in set.folders() {
            assert!(
                PACKS
                    .iter()
                    .filter(|known| known.built)
                    .any(|known| known.folders.contains(&folder)),
                "the folder `{folder}` of `{kind}` is in no built pack's row"
            );
        }
        for known in PACKS.iter().filter(|known| known.built) {
            for folder in known.folders {
                assert!(
                    set.folders().any(|(registered, _)| registered == *folder),
                    "`{}` lists the folder `{folder}`, which no pack registered",
                    known.feature
                );
            }
        }
        for known in PACKS.iter().filter(|known| known.built) {
            assert!(
                seen.contains(&known.feature),
                "`{}` is built and registers nothing",
                known.feature
            );
        }
    }
}

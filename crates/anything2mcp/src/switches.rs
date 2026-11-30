//! What a person switches on at run time beside the packs: the doors the
//! engine serves and the toolsets of its MCP door (decision 0509). The
//! settings `doors.enabled` and `toolsets.enabled` hold them; this module
//! turns them into refusals by name, where a request or the stdio proxy
//! meets one that is off. The local channel the command line uses is never
//! off: without it nothing could switch anything back on.

use a2m_actions::Settings;
use a2m_core::Failure;
use a2m_local::ClientLabel;

use crate::codes;

/// The setting of the doors switched on.
const DOORS_ENABLED: &str = "doors.enabled";
/// The setting of the toolsets switched on.
const TOOLSETS_ENABLED: &str = "toolsets.enabled";

/// The door of the stdio proxy and the MCP endpoints.
pub(crate) const MCP: &str = "mcp";
/// The door of the REST routes, for any program but the command line.
pub(crate) const REST: &str = "rest";

/// The refusal of the door `door`, when the settings switched it off.
pub(crate) fn door_off(settings: &Settings, door: &str) -> Option<Failure> {
    let on = settings.list(DOORS_ENABLED);
    (!on.iter().any(|named| named == door)).then(|| {
        codes::row::DOOR_DISABLED.failure(
            format!("The door `{door}` is switched off by the setting `{DOORS_ENABLED}`."),
            format!(
                "Add `{door}` to the setting `{DOORS_ENABLED}`, or remove that setting so that every door is on, then start the engine again."
            ),
        )
    })
}

/// The refusal of the toolset `toolset`, when the settings switched it off.
pub(crate) fn toolset_off(settings: &Settings, toolset: &str) -> Option<Failure> {
    let on = settings.list(TOOLSETS_ENABLED);
    (!on.iter().any(|named| named == toolset)).then(|| {
        codes::row::TOOLSET_DISABLED.failure(
            format!(
                "The toolset `{toolset}` is switched off by the setting `{TOOLSETS_ENABLED}`; on: {}.",
                if on.is_empty() {
                    "none".to_owned()
                } else {
                    on.iter()
                        .map(|name| format!("`{name}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            ),
            format!(
                "Ask for a toolset that is on, or add `{toolset}` to the setting `{TOOLSETS_ENABLED}`, then start the engine again."
            ),
        )
    })
}

/// The refusal of a request to `path` from a client of `label`, when it
/// came through a door or asks for a toolset that is off: the MCP
/// endpoints are the `mcp` door, each of one toolset; the REST routes are
/// the `rest` door for every client but the command line.
pub(crate) fn request_off(settings: &Settings, path: &str, label: &ClientLabel) -> Option<Failure> {
    if let Some(rest) = path.strip_prefix("/mcp/") {
        let toolset = rest.split('/').next().unwrap_or_default();
        return door_off(settings, MCP).or_else(|| toolset_off(settings, toolset));
    }
    if *label == ClientLabel::CommandLine {
        return None;
    }
    door_off(settings, REST)
}

#[cfg(test)]
mod tests {
    use a2m_actions::{Settings, Sources};
    use a2m_local::ClientLabel;

    use super::request_off;

    fn with(flags: &[(&str, &str)]) -> Settings {
        let mut sources = Sources::none();
        sources.flags = flags
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        Settings::load(&sources).unwrap()
    }

    #[test]
    fn a_door_or_toolset_that_is_off_is_refused_by_name_and_the_command_line_never_is() {
        let sdk = ClientLabel::Sdk("python".to_owned());
        let agent = ClientLabel::mcp("bridge");
        let line = ClientLabel::CommandLine;
        // By default every door and toolset is on.
        let all = Settings::defaults();
        for (path, label) in [
            ("/mcp/use", &agent),
            ("/mcp/build", &agent),
            ("/v1/actions/tool.search", &sdk),
        ] {
            assert!(request_off(&all, path, label).is_none(), "{path}");
        }
        let no_mcp = with(&[("doors.enabled", "rest")]);
        let refused = request_off(&no_mcp, "/mcp/use", &agent).unwrap();
        assert_eq!(refused.code().as_str(), "door_disabled");
        assert!(refused.message().contains("`mcp`"), "{refused}");
        assert!(request_off(&no_mcp, "/v1/actions/tool.search", &sdk).is_none());
        let no_rest = with(&[("doors.enabled", "mcp")]);
        let refused = request_off(&no_rest, "/v1/actions/tool.search", &sdk).unwrap();
        assert_eq!(refused.code().as_str(), "door_disabled");
        // The command line's own channel is never off.
        let none = with(&[("doors.enabled", "")]);
        assert!(request_off(&none, "/v1/actions/doctor.run", &line).is_none());
        let use_only = with(&[("toolsets.enabled", "use")]);
        assert!(request_off(&use_only, "/mcp/use", &agent).is_none());
        let refused = request_off(&use_only, "/mcp/build", &agent).unwrap();
        assert_eq!(refused.code().as_str(), "toolset_disabled");
        assert!(refused.message().contains("`build`"), "{refused}");
    }
}

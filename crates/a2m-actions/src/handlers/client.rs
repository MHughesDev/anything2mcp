//! `client.connect` (decisions 0219 and 0496): the configuration block an
//! MCP client needs to start `anything2mcp stdio` for this project.
//!
//! No client is special. `generic` prints the block and writes no file.
//! Every other client is named by a client profile, which is data: a file
//! the local user keeps in the `clients` folder of the user's settings
//! folder, `<name>.toml`, or one of the profiles this build carries in
//! `clients/` beside this crate, compiled in. A profile the user keeps wins
//! over a carried one of the same name, and the answer says which was used.
//! Nothing here branches on a profile's name.
//!
//! ```toml
//! format = "json"                 # or "toml"
//! key = "servers"                 # where the entry goes, dot-separated
//! [path]
//! linux = "~/.config/example-client/mcp.json"
//! macos = "~/Library/Application Support/example-client/mcp.json"
//! windows = "~/AppData/Roaming/example-client/mcp.json"
//! [entry_extra]                   # fields the client needs beside
//! type = "stdio"                  # `command`, `args`, and `env`
//! ```
//!
//! A path that starts with `~/` is under the person's home folder; any
//! other must be a full path. A system the profile names no path for is
//! refused, with the systems it does name. Writing is a local person's
//! act, never an agent's: the change is shown first, and written only when
//! `yes` is given. Only the entry of this name under the key is set; every
//! other entry of the file is kept as it was. A TOML file is edited in that
//! one table, every other byte of it kept, and is read again before it is
//! written to prove that nothing else changed in meaning. The file is
//! written whole under another name beside it and renamed over it. A file
//! that does not read as a JSON object, or as a TOML document, is refused,
//! and nothing is written.

use std::path::{Path, PathBuf};

use a2m_core::Failure;
use serde_json::{Map, Value as Json, json};

use super::build::off_thread;
use super::handler;
use crate::codes;
use crate::dispatch::{Next, Output};
use crate::paths::OsFamily;

/// The profile every build has: the block on standard output, no file.
pub(crate) const GENERIC: &str = "generic";

/// The client profiles this build carries, as data (decision 0496). Each is
/// read as any profile the user keeps is, and one the user keeps under the
/// same name wins.
const SHIPPED: &[(&str, &str)] = &[
    (
        "claude-code",
        include_str!("../../clients/claude-code.toml"),
    ),
    (
        "claude-desktop",
        include_str!("../../clients/claude-desktop.toml"),
    ),
    ("codex", include_str!("../../clients/codex.toml")),
    ("cursor", include_str!("../../clients/cursor.toml")),
    ("vscode", include_str!("../../clients/vscode.toml")),
];

/// The largest client configuration file read. A client that keeps its
/// own state in the same file as its servers can make it large.
const LARGEST_FILE: u64 = 16 * 1024 * 1024;

/// The fields of the entry this command builds, which a profile's
/// `entry_extra` may not set.
const BUILT_FIELDS: [&str; 3] = ["command", "args", "env"];

/// The form of a client's configuration file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Json,
    Toml,
}

/// A client profile, as its data file states it.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    format: String,
    key: String,
    path: ClientProfilePaths,
    #[serde(default)]
    entry_extra: toml::Table,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientProfilePaths {
    linux: Option<String>,
    macos: Option<String>,
    windows: Option<String>,
}

/// A client profile, read and checked.
#[derive(Debug, Clone)]
struct ClientProfile {
    format: Format,
    key: String,
    path: ClientProfilePaths,
    /// The fields the client needs in the entry beside the built ones.
    entry_extra: Map<String, Json>,
    /// Where the profile was found: `kept`, in the user's settings folder,
    /// or `shipped`, carried by this build.
    from: &'static str,
}

fn refused(message: impl Into<String>, fix: impl Into<String>) -> Failure {
    codes::input(codes::CLIENT_CONFIG_REFUSED, message, fix)
}

/// A profile's name: a plain word, so that it names a file of the
/// profiles folder and nothing else.
fn checked_name(name: &str) -> Result<&str, Failure> {
    let plain = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    // A name Windows keeps for a device names the device, not a file, as
    // `con.toml` does (decision 0431).
    if a2m_core::is_kept_for_a_device(name) {
        return Err(codes::input(
            codes::SCHEMA_INVALID,
            format!(
                "`{name}` is not a valid client profile name; Windows keeps `{name}` for a device, so a file of that name cannot be made there, and the name is refused on every system."
            ),
            format!(
                "Give the client profile a name Windows does not keep for a device, such as `{name}_main`."
            ),
        ));
    }
    if plain {
        Ok(name)
    } else {
        Err(codes::input(
            codes::SCHEMA_INVALID,
            "A client profile's name is a plain word of lowercase letters, digits, `_`, and `-`.",
            format!(
                "Name a profile this build carries ({}), one kept in the `clients` folder of the settings folder, or `{GENERIC}`.",
                shipped_names()
            ),
        ))
    }
}

/// The names of the profiles this build carries, for a message.
fn shipped_names() -> String {
    SHIPPED
        .iter()
        .map(|(name, _)| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Reads a profile's text; `shown` names where it came from in a message.
fn parsed_profile(text: &str, shown: &str, from: &'static str) -> Result<ClientProfile, Failure> {
    let read: ProfileFile = toml::from_str(text).map_err(|_| {
        refused(
            format!("The client profile `{shown}` does not read as a profile."),
            "Give it `format` (`json` or `toml`), `key`, a `[path]` table with `linux`, `macos`, or `windows`, and, if the client needs them, `[entry_extra]` fields.",
        )
    })?;
    let format = match read.format.as_str() {
        "json" => Format::Json,
        "toml" => Format::Toml,
        other => {
            return Err(refused(
                format!(
                    "The client profile `{shown}` names the format `{other}`, and only `json` and `toml` are built."
                ),
                "Use a client whose configuration is a JSON or TOML file, or `generic`, which prints the block.",
            ));
        }
    };
    if let Some(field) = BUILT_FIELDS
        .iter()
        .find(|field| read.entry_extra.contains_key(**field))
    {
        return Err(refused(
            format!(
                "The client profile `{shown}` sets `{field}` in `entry_extra`, and this command builds that field itself."
            ),
            "Leave `command`, `args`, and `env` out of `entry_extra`.",
        ));
    }
    let entry_extra = match serde_json::to_value(&read.entry_extra) {
        Ok(Json::Object(map)) => map,
        _ => {
            return Err(refused(
                format!(
                    "The `entry_extra` of the client profile `{shown}` does not read as fields."
                ),
                "Give `entry_extra` plain values: text, numbers, true or false, and lists of them.",
            ));
        }
    };
    Ok(ClientProfile {
        format,
        key: read.key,
        path: read.path,
        entry_extra,
        from,
    })
}

/// The profile `name`: the one kept in `folder` when there is one, else
/// the one this build carries.
fn client_profile(folder: &Path, name: &str) -> Result<ClientProfile, Failure> {
    let file = folder.join(format!("{name}.toml"));
    match std::fs::read_to_string(&file) {
        Ok(text) => return parsed_profile(&text, &file.display().to_string(), "kept"),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(refused(
                format!("The client profile `{}` cannot be read.", file.display()),
                "Make the file readable, or move it aside to use the profile this build carries.",
            ));
        }
        Err(_) => {}
    }
    let Some((_, text)) = SHIPPED.iter().find(|(shipped, _)| *shipped == name) else {
        return Err(codes::input(
            codes::NOT_FOUND,
            format!(
                "No client profile `{name}` is kept in `{}`, and this build carries none of that name.",
                folder.display()
            ),
            format!(
                "Name one this build carries ({}); or write `{name}.toml` there, with `format`, `key`, and a `[path]` for this system; or use `{GENERIC}`, which prints the block.",
                shipped_names()
            ),
        ));
    };
    parsed_profile(text, name, "shipped")
}

/// The name a message gives a family of system.
fn system_name(os: OsFamily) -> &'static str {
    match os {
        OsFamily::Linux => "Linux",
        OsFamily::MacOs => "macOS",
        OsFamily::Windows => "Windows",
    }
}

/// The file a profile names on the system `os`.
fn file_of(
    profile: &ClientProfile,
    name: &str,
    home: Option<&Path>,
    os: OsFamily,
) -> Result<PathBuf, Failure> {
    let of = |os: OsFamily| match os {
        OsFamily::Linux => profile.path.linux.as_deref(),
        OsFamily::MacOs => profile.path.macos.as_deref(),
        OsFamily::Windows => profile.path.windows.as_deref(),
    };
    let given = of(os).ok_or_else(|| {
        let named: Vec<&str> = [OsFamily::Linux, OsFamily::MacOs, OsFamily::Windows]
            .into_iter()
            .filter(|other| of(*other).is_some())
            .map(system_name)
            .collect();
        let named = if named.is_empty() {
            "no system".to_owned()
        } else {
            named.join(" and ")
        };
        refused(
            format!(
                "The client profile `{name}` names no file for {}; it names one for {named}, so nothing was written.",
                system_name(os)
            ),
            format!(
                "Use the client on a system it names a file for, add the file's path for {} under `[path]` in a profile `{name}.toml` kept in the `clients` folder of the settings folder, or use `{GENERIC}`, which prints the block.",
                system_name(os)
            ),
        )
    })?;
    let path = match given.strip_prefix("~/") {
        Some(rest) => home
            .ok_or_else(|| {
                refused(
                    "The profile's path is under the home folder, and this system names none.",
                    "Give the path in full in the profile.",
                )
            })?
            .join(rest),
        None => PathBuf::from(given),
    };
    if !path.is_absolute() {
        return Err(refused(
            format!("The client profile `{name}` names a path that is not a full path."),
            "Give the path in full, or under `~/`.",
        ));
    }
    Ok(path)
}

/// The JSON object at `key`, dot-separated, inside `root`, made where it
/// is missing. `None` when something on the way is not an object.
fn object_at<'a>(root: &'a mut Map<String, Json>, key: &str) -> Option<&'a mut Map<String, Json>> {
    let mut at = root;
    for part in key.split('.').filter(|part| !part.is_empty()) {
        at = at
            .entry(part.to_owned())
            .or_insert_with(|| Json::Object(Map::new()))
            .as_object_mut()?;
    }
    Some(at)
}

/// The TOML table at `key`, dot-separated, inside `root`, made where it is
/// missing as a table that holds only tables. `None` when something on the
/// way is not a table written as a header, such as an inline table.
fn table_at<'a>(root: &'a mut toml_edit::Table, key: &str) -> Option<&'a mut toml_edit::Table> {
    let mut at = root;
    for part in key.split('.').filter(|part| !part.is_empty()) {
        at = at
            .entry(part)
            .or_insert_with(|| {
                let mut made = toml_edit::Table::new();
                made.set_implicit(true);
                toml_edit::Item::Table(made)
            })
            .as_table_mut()?;
    }
    Some(at)
}

/// A JSON value as a TOML value; `None` for a null, which TOML has not.
fn toml_value(value: &Json) -> Option<toml_edit::Value> {
    Some(match value {
        Json::Null => return None,
        Json::Bool(flag) => toml_edit::Value::from(*flag),
        Json::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(whole), _) => toml_edit::Value::from(whole),
            (None, Some(other)) => toml_edit::Value::from(other),
            (None, None) => return None,
        },
        Json::String(text) => toml_edit::Value::from(text.as_str()),
        Json::Array(items) => {
            let mut array = toml_edit::Array::new();
            for item in items {
                array.push(toml_value(item)?);
            }
            toml_edit::Value::Array(array)
        }
        Json::Object(fields) => {
            let mut table = toml_edit::InlineTable::new();
            for (name, field) in fields {
                table.insert(name, toml_value(field)?);
            }
            toml_edit::Value::InlineTable(table)
        }
    })
}

/// What setting the entry comes to: the entry found before, the change
/// (`add`, `replace`, or `same`), and whether the file was written.
type Outcome = (Option<Json>, &'static str, bool);

/// The change `before` to `entry` is.
fn change_of(before: Option<&Json>, entry: &Json) -> &'static str {
    match before {
        None => "add",
        Some(found) if found == entry => "same",
        Some(_) => "replace",
    }
}

/// Reads the client's file as text: `None` when there is none yet.
fn file_text(file: &Path) -> Result<Option<String>, Failure> {
    match std::fs::metadata(file) {
        Ok(found) if found.is_file() && found.len() <= LARGEST_FILE => {
            std::fs::read_to_string(file).map(Some).map_err(|_| {
                refused(
                    format!(
                        "The client's file `{}` cannot be read as text.",
                        file.display()
                    ),
                    "Correct the file, or move it aside, and run the command again.",
                )
            })
        }
        Ok(_) => Err(refused(
            format!("`{}` is not a file this command reads.", file.display()),
            "Name a client's configuration file of at most sixteen megabytes in the profile.",
        )),
        Err(_) => Ok(None),
    }
}

/// Sets the entry `named` under the profile's key of the client's `file`,
/// written only when `yes` is given and something changes.
fn set_entry(
    profile: &ClientProfile,
    file: &Path,
    named: &str,
    entry: &Json,
    yes: bool,
) -> Result<Outcome, Failure> {
    let text = file_text(file)?;
    match profile.format {
        Format::Json => set_json_entry(&profile.key, file, text, named, entry, yes),
        Format::Toml => set_toml_entry(&profile.key, file, text, named, entry, yes),
    }
}

fn set_json_entry(
    key: &str,
    file: &Path,
    text: Option<String>,
    named: &str,
    entry: &Json,
    yes: bool,
) -> Result<Outcome, Failure> {
    let mut root = match text {
        None => Map::new(),
        Some(text) => match serde_json::from_str::<Json>(&text) {
            Ok(Json::Object(map)) => map,
            _ => {
                return Err(refused(
                    format!(
                        "The client's file `{}` does not read as a JSON object, so nothing was written.",
                        file.display()
                    ),
                    "Correct the file, or move it aside, and run the command again.",
                ));
            }
        },
    };
    let under = object_at(&mut root, key).ok_or_else(|| {
        refused(
            format!(
                "In `{}`, `{key}` is not an object, so nothing was written.",
                file.display()
            ),
            "Correct the profile's `key`, or the file.",
        )
    })?;
    let before = under.get(named).cloned();
    let change = change_of(before.as_ref(), entry);
    under.insert(named.to_owned(), entry.clone());
    let written = yes && change != "same";
    if written {
        let text = serde_json::to_string_pretty(&Json::Object(root)).map_err(|_| {
            refused(
                "The client's configuration could not be written out.",
                "Run the command again.",
            )
        })?;
        write_whole(file, &format!("{text}\n"))?;
    }
    Ok((before, change, written))
}

fn set_toml_entry(
    key: &str,
    file: &Path,
    text: Option<String>,
    named: &str,
    entry: &Json,
    yes: bool,
) -> Result<Outcome, Failure> {
    let not_toml = || {
        refused(
            format!(
                "The client's file `{}` does not read as a TOML document, so nothing was written.",
                file.display()
            ),
            "Correct the file, or move it aside, and run the command again.",
        )
    };
    let text = text.unwrap_or_default();
    // Read twice: once to edit, keeping every byte, and once for the
    // values, to say what was there and to prove what is written.
    let mut document: toml_edit::DocumentMut = text.parse().map_err(|_| not_toml())?;
    let values: toml::Table = toml::from_str(&text).map_err(|_| not_toml())?;
    let mut expected = match serde_json::to_value(&values) {
        Ok(Json::Object(map)) => map,
        _ => return Err(not_toml()),
    };
    let not_a_table = || {
        refused(
            format!(
                "In `{}`, `{key}` is not a table written as a header, so nothing was written.",
                file.display()
            ),
            "Write the servers as `[` table headers `]`, or correct the profile's `key`.",
        )
    };
    let under = object_at(&mut expected, key).ok_or_else(not_a_table)?;
    let before = under.get(named).cloned();
    let change = change_of(before.as_ref(), entry);
    under.insert(named.to_owned(), entry.clone());
    let Json::Object(fields) = entry else {
        return Err(not_toml());
    };
    let mut table = toml_edit::Table::new();
    // The built fields first, in the order a person reads them.
    let mut ordered: Vec<(&String, &Json)> = fields.iter().collect();
    ordered.sort_by_key(|(name, _)| {
        BUILT_FIELDS
            .iter()
            .position(|built| built == name)
            .unwrap_or(BUILT_FIELDS.len())
    });
    for (name, field) in ordered {
        let value = toml_value(field).ok_or_else(|| {
            refused(
                format!("The entry's `{name}` has no form in TOML."),
                "Leave the field out of the profile's `entry_extra`.",
            )
        })?;
        table.insert(name, toml_edit::Item::Value(value));
    }
    table_at(document.as_table_mut(), key)
        .ok_or_else(not_a_table)?
        .insert(named, toml_edit::Item::Table(table));
    let edited = document.to_string();
    // What is written must read as the file did, with only this entry set.
    let proved = toml::from_str::<toml::Table>(&edited)
        .ok()
        .and_then(|read| serde_json::to_value(&read).ok())
        == Some(Json::Object(expected));
    if !proved {
        return Err(refused(
            format!(
                "Setting the entry in `{}` would change more of the file than the entry, so nothing was written.",
                file.display()
            ),
            "Set the entry by hand, as `--print` shows it, or move the file aside and run the command again.",
        ));
    }
    let written = yes && change != "same";
    if written {
        write_whole(file, &edited)?;
    }
    Ok((before, change, written))
}

/// Writes `text` to `file` whole: under another name beside it, then
/// renamed over it.
fn write_whole(file: &Path, text: &str) -> Result<(), Failure> {
    let cannot = |what: &str| {
        refused(
            format!(
                "The client's file `{}` could not be {what}.",
                file.display()
            ),
            "Check that the folder exists and is yours, then run the command again.",
        )
    };
    let folder = file.parent().ok_or_else(|| cannot("written"))?;
    std::fs::create_dir_all(folder).map_err(|_| cannot("given its folder"))?;
    let name = file
        .file_name()
        .ok_or_else(|| cannot("written"))?
        .to_string_lossy()
        .into_owned();
    let beside = folder.join(format!(".{name}.anything2mcp-new"));
    std::fs::write(&beside, text).map_err(|_| cannot("written"))?;
    std::fs::rename(&beside, file).map_err(|_| {
        let _ = std::fs::remove_file(&beside);
        cannot("renamed into place")
    })
}

/// The entry with the fields a profile adds, the built fields last so that
/// none is replaced.
fn with_extra(entry: &Json, profile: &ClientProfile) -> Json {
    let mut merged = profile.entry_extra.clone();
    if let Json::Object(built) = entry {
        for (name, value) in built {
            merged.insert(name.clone(), value.clone());
        }
    }
    Json::Object(merged)
}

handler!(
    /// `client.connect`: the configuration an MCP client needs to start the
    /// stdio proxy for this project, printed, or set in the client's file a
    /// profile names, as a local person's act.
    client_connect,
    |kernel, call| {
        let client = checked_name(call.text("client").unwrap_or(GENERIC))?.to_owned();
        let entry_name = call.text("name").unwrap_or("anything2mcp").to_owned();
        if entry_name.is_empty() || entry_name.contains('.') {
            return Err(codes::input(
                codes::SCHEMA_INVALID,
                "The server entry's name is a word with no dot in it.",
                "Leave `name` out to use `anything2mcp`.",
            ));
        }
        let toolset = call.text("toolset").unwrap_or("use").to_owned();
        let project = call.project_folder()?.to_path_buf();
        let program = std::env::current_exe().map_err(|_| {
            refused(
                "This engine cannot name its own program, so no client can be told how to start it.",
                "Run the command from the installed `anything2mcp`.",
            )
        })?;
        let mut args = vec![
            json!("--project"),
            json!(project.display().to_string()),
            json!("stdio"),
        ];
        if toolset != "use" {
            args.extend([json!("--toolset"), json!(toolset)]);
        }
        let mut entry = json!({"command": program.display().to_string(), "args": args});
        // An engine whose folders are all under one home was given it by
        // `A2M_HOME`: the client is given it too, or the stdio proxy it starts
        // would look for another engine. Never the passphrase.
        let paths = kernel.paths();
        if let Some(home) = paths
            .data
            .parent()
            .filter(|home| crate::paths::Paths::under(home) == *paths)
        {
            entry["env"] = json!({crate::paths::HOME_VARIABLE: home.display().to_string()});
        }
        let print = call.flag("print") == Some(true);
        if client == GENERIC {
            // Printed, and no file is read or written.
            let block = json!({ entry_name.clone(): entry.clone() });
            return Ok(Output::ok(json!({
                "client": client,
                "name": entry_name,
                "entry": entry,
                "block": block,
                "written": false,
            })));
        }
        // Writing a client's file changes what a client starts: a local
        // person's act, never an agent's.
        if call.caller.is_agent && !print {
            return Err(codes::policy(
                codes::PERSON_REQUIRED,
                "Setting a client's configuration changes what that client starts, so it is a person's act, never an agent's.",
                format!(
                    "Ask the person to run `anything2mcp connect {client}` at a terminal; `--print` shows the block without writing it."
                ),
            ));
        }
        let folder = kernel.paths().config.join("clients");
        let home = kernel.inner.places.home().map(Path::to_path_buf);
        let yes = call.flag("yes") == Some(true);
        let (built, named, profile_name) = (entry, entry_name.clone(), client.clone());
        let (entry, from, found) = off_thread(move || {
            let profile = client_profile(&folder, &profile_name)?;
            let entry = with_extra(&built, &profile);
            if print {
                // Printed in the client's own shape, and no file is read.
                return Ok((entry, profile.from, None));
            }
            let file = file_of(
                &profile,
                &profile_name,
                home.as_deref(),
                OsFamily::current(),
            )?;
            let outcome = set_entry(&profile, &file, &named, &entry, yes)?;
            Ok((entry, profile.from, Some((file, outcome))))
        })
        .await?;
        let block = json!({ entry_name.clone(): entry.clone() });
        let Some((file, (before, change, written))) = found else {
            return Ok(Output::ok(json!({
                "client": client,
                "profile": from,
                "name": entry_name,
                "entry": entry,
                "block": block,
                "written": false,
            })));
        };
        let mut output = Output::ok(json!({
            "client": client,
            "profile": from,
            "name": entry_name,
            "entry": entry,
            "block": block,
            "file": file.display().to_string(),
            "before": before,
            "change": change,
            "written": written,
        }));
        if !written && change != "same" {
            let mut input = call.input.clone();
            input.insert("yes".to_owned(), json!(true));
            output = output.then(Next::new(
                "client.connect",
                Json::Object(input),
                "to write the change shown, once the person has read it",
            ));
        }
        Ok(output)
    }
);

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "a test: a helper that cannot do its work stops the test"
    )]

    use std::path::{Path, PathBuf};

    use serde_json::{Value as Json, json};

    use super::{
        Format, OsFamily, SHIPPED, checked_name, client_profile, file_of, parsed_profile,
        set_entry, with_extra,
    };
    use crate::codes;

    /// A folder of its own under the system's temporary folder, removed
    /// when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "a2m-client-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The synthetic copy of each shipped profile's client file, with an
    /// unrelated entry already in it.
    fn fixture(name: &str) -> &'static str {
        match name {
            "claude-code" => include_str!("../../tests/clients/claude-code.json"),
            "claude-desktop" => include_str!("../../tests/clients/claude-desktop.json"),
            "codex" => include_str!("../../tests/clients/codex.toml"),
            "cursor" => include_str!("../../tests/clients/cursor.json"),
            "vscode" => include_str!("../../tests/clients/vscode.json"),
            other => panic!("no fixture for the shipped profile `{other}`"),
        }
    }

    /// A file's values, in JSON, whichever form it is in.
    fn values(format: Format, text: &str) -> Json {
        match format {
            Format::Json => serde_json::from_str(text).unwrap(),
            Format::Toml => {
                serde_json::to_value(toml::from_str::<toml::Table>(text).unwrap()).unwrap()
            }
        }
    }

    /// The value at `key`, dot-separated.
    fn at<'a>(root: &'a Json, key: &str) -> &'a Json {
        key.split('.').fold(root, |at, part| &at[part])
    }

    fn built_entry() -> Json {
        json!({
            "command": "/opt/example/anything2mcp",
            "args": ["--project", "/home/someone/example", "stdio"],
            "env": {"A2M_HOME": "/home/someone/.a2m"},
        })
    }

    /// Decision 0496: every profile this build carries is read as one the
    /// user keeps, under a name a profile may have, and none sets a field
    /// the command builds.
    #[test]
    fn every_shipped_profile_reads_and_names_a_file_for_some_system() {
        assert_eq!(SHIPPED.len(), 5);
        for (name, text) in SHIPPED {
            assert_eq!(checked_name(name).unwrap(), *name);
            let profile = parsed_profile(text, name, "shipped").unwrap();
            let home = Path::new(if cfg!(windows) {
                "C:/Users/someone"
            } else {
                "/home/someone"
            });
            let named = [OsFamily::Linux, OsFamily::MacOs, OsFamily::Windows]
                .into_iter()
                .filter(|os| file_of(&profile, name, Some(home), *os).is_ok())
                .count();
            assert!(named >= 2, "{name}");
            for field in ["command", "args", "env"] {
                assert!(!profile.entry_extra.contains_key(field), "{name}");
            }
        }
    }

    /// Decision 0496: for each carried client, in a home folder of the
    /// test's own on every system its profile names a file for, the change
    /// to that client's file is shown and nothing is written without
    /// `yes`; with it only the `anything2mcp` entry is set, and the other
    /// entry and every other key are kept; asked again, nothing changes;
    /// and a file that does not read is refused and left as it is.
    #[test]
    fn each_shipped_client_is_given_the_entry_and_keeps_everything_else() {
        for (name, text) in SHIPPED {
            let profile = parsed_profile(text, name, "shipped").unwrap();
            for os in [OsFamily::Linux, OsFamily::MacOs, OsFamily::Windows] {
                let home = Folder::new(&format!("{name}-{os:?}"));
                let Ok(file) = file_of(&profile, name, Some(home.path()), os) else {
                    continue;
                };
                assert!(file.starts_with(home.path()), "{name} {os:?}");
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                let original = fixture(name);
                std::fs::write(&file, original).unwrap();
                let entry = with_extra(&built_entry(), &profile);
                for (field, value) in &profile.entry_extra {
                    assert_eq!(&entry[field], value, "{name}");
                }

                // Shown, and nothing written.
                let (before, change, written) =
                    set_entry(&profile, &file, "anything2mcp", &entry, false).unwrap();
                assert_eq!((before, change, written), (None, "add", false), "{name}");
                assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "{name}");

                // Written: the entry is set, and all else is kept.
                let (_, change, written) =
                    set_entry(&profile, &file, "anything2mcp", &entry, true).unwrap();
                assert_eq!((change, written), ("add", true), "{name}");
                let now = std::fs::read_to_string(&file).unwrap();
                let mut was = values(profile.format, original);
                let read = values(profile.format, &now);
                assert_eq!(at(&read, &profile.key)["anything2mcp"], entry, "{name}");
                assert_eq!(
                    at(&read, &profile.key)["other"],
                    at(&was, &profile.key)["other"],
                    "{name}"
                );
                let mut under = &mut was;
                for part in profile.key.split('.') {
                    under = &mut under[part];
                }
                under["anything2mcp"] = entry.clone();
                assert_eq!(read, was, "{name}: only the entry is new");
                if profile.format == Format::Toml {
                    // Every byte of the rest of the file is kept, comments
                    // with it: without the entry's table, the file is as
                    // it was.
                    let header = format!("[{}.anything2mcp]", profile.key);
                    let start = now.find(&header).unwrap();
                    let end = now[start..]
                        .find("\n\n")
                        .map_or(now.len(), |at| start + at + 2);
                    assert_eq!(
                        format!("{}{}", &now[..start], &now[end..]),
                        original,
                        "{name}:\n{now}"
                    );
                    assert!(
                        now[start..].starts_with(&format!("{header}\ncommand = ")),
                        "{name}:\n{now}"
                    );
                }

                // Asked again, nothing changes.
                let (before, change, written) =
                    set_entry(&profile, &file, "anything2mcp", &entry, true).unwrap();
                assert_eq!(before.as_ref(), Some(&entry), "{name}");
                assert_eq!((change, written), ("same", false), "{name}");

                // A file that does not read is refused and left alone.
                let unreadable = "not = = a configuration {";
                std::fs::write(&file, unreadable).unwrap();
                let refused = set_entry(&profile, &file, "anything2mcp", &entry, true).unwrap_err();
                assert_eq!(refused.code(), &codes::CLIENT_CONFIG_REFUSED, "{name}");
                assert_eq!(std::fs::read_to_string(&file).unwrap(), unreadable);
            }
        }
    }

    /// A TOML file whose servers are written as an inline table cannot be
    /// set in one table header, and is refused as it stands.
    #[test]
    fn a_toml_file_with_its_servers_inline_is_refused_and_kept() {
        let (_, text) = SHIPPED
            .iter()
            .find(|(_, text)| text.contains("\"toml\""))
            .unwrap();
        let profile = parsed_profile(text, "toml-client", "shipped").unwrap();
        let home = Folder::new("inline");
        let file = home.path().join("config.toml");
        let inline = format!(
            "{} = {{ other = {{ command = \"other-program\" }} }}\n",
            profile.key
        );
        std::fs::write(&file, &inline).unwrap();
        let refused = set_entry(&profile, &file, "anything2mcp", &built_entry(), true).unwrap_err();
        assert_eq!(refused.code(), &codes::CLIENT_CONFIG_REFUSED);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), inline);
    }

    /// Decision 0496: a profile the user keeps wins over a carried one of
    /// the same name; a carried one is used when the user keeps none; and a
    /// system a profile names no file for is refused with the systems it
    /// does name.
    #[test]
    fn a_kept_profile_wins_and_a_system_with_no_file_is_refused_by_name() {
        let folder = Folder::new("kept");
        let (name, text) = SHIPPED[0];
        assert_eq!(client_profile(folder.path(), name).unwrap().from, "shipped");
        std::fs::write(
            folder.path().join(format!("{name}.toml")),
            "format = \"json\"\nkey = \"servers\"\n[path]\nmacos = \"~/kept.json\"\n",
        )
        .unwrap();
        let kept = client_profile(folder.path(), name).unwrap();
        assert_eq!((kept.from, kept.key.as_str()), ("kept", "servers"));
        assert_ne!(
            parsed_profile(text, name, "shipped").unwrap().key,
            "servers"
        );
        let refused = file_of(&kept, name, Some(folder.path()), OsFamily::Linux).unwrap_err();
        assert_eq!(refused.code(), &codes::CLIENT_CONFIG_REFUSED);
        assert!(
            refused
                .message()
                .contains("no file for Linux; it names one for macOS"),
            "{refused:?}"
        );
        let missing = client_profile(folder.path(), "example").unwrap_err();
        assert_eq!(missing.code(), &codes::NOT_FOUND);
        assert!(
            missing.next_step().contains(&format!("`{name}`")),
            "{missing:?}"
        );
        // A profile may not set a field the command builds.
        let builds = parsed_profile(
            "format = \"json\"\nkey = \"servers\"\n[path]\nlinux = \"/x.json\"\n[entry_extra]\ncommand = \"other\"\n",
            "example",
            "kept",
        )
        .unwrap_err();
        assert_eq!(builds.code(), &codes::CLIENT_CONFIG_REFUSED);
    }

    /// Decision 0431: a profile is the file `<name>.toml`, and a name
    /// Windows keeps for a device names the device there, so it is refused
    /// on every system with the reason; a word that only begins like one is
    /// a name.
    #[test]
    fn a_profile_named_as_a_windows_device_is_refused_with_the_reason() {
        for device in ["con", "prn", "aux", "nul", "com0", "com9", "lpt1"] {
            let refused = checked_name(device).unwrap_err();
            assert_eq!(refused.code(), &codes::SCHEMA_INVALID, "{device}");
            assert!(
                refused.message().contains("Windows keeps"),
                "{device}: {refused:?}"
            );
            assert!(
                refused.next_step().contains(&format!("{device}_main")),
                "{device}: {refused:?}"
            );
        }
        for name in ["console", "nulls", "com10", "generic", "my-client", "2nd"] {
            assert_eq!(checked_name(name).unwrap(), name);
        }
        assert!(checked_name("Con").is_err());
        assert!(checked_name("../con").is_err());
    }

    /// Decision 0506, point 2: no code path of the engine but
    /// `client.connect` writes a client's configuration file. The writers
    /// of this module are private to it, so no other module can call them;
    /// the one that resolves a profile's file, and the one that sets an
    /// entry in it, are called only from `client.connect`'s handler; and no
    /// source file of any crate names a shipped profile's file, which is
    /// known only as the profile's data. The behavioural half is the
    /// product crate's test `client_files`.
    #[test]
    fn only_client_connect_reaches_a_client_configuration_file() {
        let here = include_str!("client.rs");
        let code = here.split("#[cfg(test)]").next().unwrap();
        for writer in [
            "fn write_whole(",
            "fn set_entry(",
            "fn set_json_entry(",
            "fn set_toml_entry(",
            "fn file_of(",
        ] {
            let at = code.find(writer).unwrap_or_else(|| panic!("{writer}"));
            let line_start = code[..at].rfind('\n').map_or(0, |i| i + 1);
            assert_eq!(
                code[line_start..at].trim(),
                "",
                "`{writer}` is no longer private to this module"
            );
        }
        let handler = code.find("    client_connect,\n").unwrap();
        for called in ["= file_of(\n", "set_entry(&profile"] {
            let calls: Vec<usize> = code.match_indices(called).map(|(at, _)| at).collect();
            assert_eq!(calls.len(), 1, "{called}");
            assert!(calls[0] > handler, "{called} is called outside the handler");
        }
        let writes: Vec<usize> = code
            .match_indices("write_whole(file, ")
            .map(|(at, _)| at)
            .collect();
        assert_eq!(
            writes.len(),
            2,
            "write_whole is called {} times",
            writes.len()
        );
        for at in writes {
            let inside = code[..at].rfind("\nfn ").unwrap();
            let owner = &code[inside + 4..];
            assert!(
                owner.starts_with("set_json_entry(") || owner.starts_with("set_toml_entry("),
                "write_whole is called from {}",
                &owner[..owner.find('(').unwrap()]
            );
        }
        // Every shipped profile's files, as the profiles name them.
        let mut files = Vec::new();
        for (name, text) in SHIPPED {
            let profile = parsed_profile(text, name, "shipped").unwrap();
            for path in [profile.path.linux, profile.path.macos, profile.path.windows]
                .into_iter()
                .flatten()
            {
                files.push(path.trim_start_matches("~/").to_owned());
            }
        }
        assert!(files.len() >= 9, "{files:?}");
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut sources = Vec::new();
        let mut folders = vec![crates];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|name| name != "target") {
                        folders.push(path);
                    }
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    sources.push(path);
                }
            }
        }
        assert!(sources.len() > 100, "{}", sources.len());
        for source in sources {
            let text = std::fs::read_to_string(&source).unwrap();
            for file in &files {
                assert!(
                    !text.contains(file.as_str()),
                    "{} names the client file `{file}`",
                    source.display()
                );
            }
        }
    }
}

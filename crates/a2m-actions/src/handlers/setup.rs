//! `setup.run` (decision 0509): which kinds of system this installation
//! works with. Without `packs` it lists the packs of the build, each with
//! the description its manifest gives, and asks which the person wants.
//! With `packs` it shows the exact setting it would write to the user's
//! settings file, `packs.enabled = [...]`, and writes it only when `yes`
//! is given, as a local person's act. Every part of a pack chosen comes
//! with it: a provider whose manifest says it is `part_of` another is
//! switched on with that one and is not offered alone. The file is edited
//! in that one key, every other byte of it kept, read again before it is
//! written to prove nothing else changed in meaning, and written whole
//! under another name beside it and renamed over it, as `client.connect`
//! writes a client's file.

use std::path::Path;

use a2m_core::{Availability, Failure};
use a2m_provider::{ProviderKind, ProviderListing};
use serde_json::{Map, Value as Json, json};

use super::build::off_thread;
use super::handler;
use crate::codes;
use crate::dispatch::{Next, Output};

/// The setting `setup` writes.
const PACKS_ENABLED: &str = "packs.enabled";

/// The question the answer asks when no pack was named.
const QUESTION: &str = "Which kinds of system do you want Anything2MCP to work with? Name the packs, as `anything2mcp setup --packs http,web`; the setting is shown before anything is written.";

/// The most bytes of a settings file `setup` reads.
const LARGEST_FILE: u64 = 1024 * 1024;

fn refused(message: impl Into<String>, fix: impl Into<String>) -> Failure {
    codes::input(codes::SETTINGS_INVALID, message, fix)
}

/// One pack a person may choose: its main provider, and the providers that
/// are part of it.
struct Choice {
    name: String,
    description: String,
    providers: Vec<String>,
}

/// The packs of this build a person may choose, in name order.
fn choices(listing: &[ProviderListing]) -> Vec<Choice> {
    let packs: Vec<&ProviderListing> = listing
        .iter()
        .filter(|provider| provider.kind == ProviderKind::Pack)
        .collect();
    packs
        .iter()
        .filter(|provider| provider.manifest.provider.part_of.is_none())
        .map(|main| {
            let mut providers = vec![main.name.to_string()];
            providers.extend(
                packs
                    .iter()
                    .filter(|part| part.manifest.provider.part_of.as_ref() == Some(&main.name))
                    .map(|part| part.name.to_string()),
            );
            Choice {
                name: main.name.to_string(),
                description: main.manifest.provider.description.clone(),
                providers,
            }
        })
        .collect()
}

/// The names `packs` gives: each item, and each part of an item written
/// with commas, as `--packs http,web` writes them.
fn named(call: &crate::dispatch::Call) -> Option<Vec<String>> {
    let items = call.input.get("packs")?.as_array()?;
    let mut names: Vec<String> = Vec::new();
    for item in items.iter().filter_map(Json::as_str) {
        for name in item
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
    }
    Some(names)
}

/// The setting's line as the file will hold it.
fn line_of(value: &[String]) -> String {
    format!(
        "{PACKS_ENABLED} = [{}]",
        value
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// What the user's settings file holds now, and the text with
/// `packs.enabled` set to `value`, proved to differ from it in that key
/// alone.
fn edited(file: &Path, value: &[String]) -> Result<(Option<Json>, String), Failure> {
    let not_toml = || {
        refused(
            format!(
                "The user's settings file `{}` does not read as a TOML document, so nothing was written.",
                file.display()
            ),
            "Correct the file, or move it aside, and run the command again.",
        )
    };
    let text = match std::fs::metadata(file) {
        Ok(found) if found.is_file() && found.len() <= LARGEST_FILE => {
            std::fs::read_to_string(file).map_err(|_| not_toml())?
        }
        Ok(_) => {
            return Err(refused(
                format!(
                    "`{}` is not a settings file this command reads.",
                    file.display()
                ),
                "Move it aside, and run the command again.",
            ));
        }
        Err(_) => String::new(),
    };
    let mut document: toml_edit::DocumentMut = text.parse().map_err(|_| not_toml())?;
    let values: toml::Table = toml::from_str(&text).map_err(|_| not_toml())?;
    let mut expected = match serde_json::to_value(&values) {
        Ok(Json::Object(map)) => map,
        _ => return Err(not_toml()),
    };
    let not_a_table = || {
        refused(
            format!(
                "In `{}`, `packs` is not a table, so nothing was written.",
                file.display()
            ),
            "Write the packs' settings under a `[packs]` table header, then run the command again.",
        )
    };
    let packs = expected
        .entry("packs".to_owned())
        .or_insert_with(|| Json::Object(Map::new()));
    let Json::Object(packs) = packs else {
        return Err(not_a_table());
    };
    let before = packs.get("enabled").cloned();
    packs.insert("enabled".to_owned(), json!(value));
    let mut array = toml_edit::Array::new();
    for name in value {
        array.push(name.as_str());
    }
    let item = document
        .entry("packs")
        .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
    // A `[packs.<pack>]` header alone leaves `packs` implicit; the key
    // needs a header of its own.
    if let Some(table) = item.as_table_mut() {
        table.set_implicit(false);
    }
    item.as_table_like_mut()
        .ok_or_else(not_a_table)?
        .insert("enabled", toml_edit::value(array));
    let edited = document.to_string();
    let proved = toml::from_str::<toml::Table>(&edited)
        .ok()
        .and_then(|read| serde_json::to_value(&read).ok())
        == Some(Json::Object(expected));
    if !proved {
        return Err(refused(
            format!(
                "Setting `{PACKS_ENABLED}` in `{}` would change more of the file than that key, so nothing was written.",
                file.display()
            ),
            format!(
                "Set it by hand as `{}`, or move the file aside and run the command again.",
                line_of(value)
            ),
        ));
    }
    Ok((before, edited))
}

/// Writes `text` to `file` whole: under another name beside it, then
/// renamed over it.
fn write_whole(file: &Path, text: &str) -> Result<(), Failure> {
    let cannot = |what: &str| {
        refused(
            format!(
                "The user's settings file `{}` could not be {what}.",
                file.display()
            ),
            "Check that the folder exists and is yours, then run the command again.",
        )
    };
    let folder = file.parent().ok_or_else(|| cannot("written"))?;
    std::fs::create_dir_all(folder).map_err(|_| cannot("given its folder"))?;
    let beside = folder.join(".settings.toml.anything2mcp-new");
    std::fs::write(&beside, text).map_err(|_| cannot("written"))?;
    std::fs::rename(&beside, file).map_err(|_| {
        let _ = std::fs::remove_file(&beside);
        cannot("renamed into place")
    })
}

handler!(
    /// `setup.run`: lists the packs of the build and asks which the person
    /// wants; given them, shows `packs.enabled` as it would be written to
    /// the user's settings file, and writes it only with `yes`.
    setup_run,
    |kernel, call| {
        let listing = kernel.providers().listing();
        let choices = choices(&listing);
        let on = |choice: &Choice| {
            listing.iter().any(|provider| {
                provider.name.as_str() == choice.name
                    && provider.availability != Availability::NotEnabled
            })
        };
        let listed: Vec<Json> = choices
            .iter()
            .map(|choice| {
                json!({
                    "name": choice.name,
                    "description": choice.description,
                    "providers": choice.providers,
                    "on": on(choice),
                })
            })
            .collect();
        let Some(names) = named(&call) else {
            return Ok(Output::ok(json!({
                "packs": listed,
                "question": QUESTION,
                "written": false,
            }))
            .then(Next::new(
                "setup.run",
                json!({"packs": ["<pack>"]}),
                "with the packs the person chose",
            )));
        };
        let mut value: Vec<String> = Vec::new();
        for name in &names {
            let Some(choice) = choices.iter().find(|choice| choice.name == *name) else {
                return Err(refused(
                    format!(
                        "`{}` is no pack of this build that a person chooses.",
                        codes::shown(name)
                    ),
                    format!(
                        "Name packs from this list: {}.",
                        choices
                            .iter()
                            .map(|choice| format!("`{}`", choice.name))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            };
            value.extend(choice.providers.iter().cloned());
        }
        // In the order the packs are listed, so that the same choice
        // writes the same line.
        value.sort_by_key(|provider| {
            choices
                .iter()
                .position(|choice| choice.providers.contains(provider))
        });
        value.dedup();
        if let Some(lock) = kernel
            .settings()
            .entry(PACKS_ENABLED)
            .filter(|entry| entry.locked)
        {
            return Err(codes::policy(
                codes::SETTING_LOCKED,
                format!(
                    "`{PACKS_ENABLED}` is locked by the installation's settings file, so a user's file cannot change it; it is now set by {}.",
                    lock.origin
                ),
                "Ask whoever installed the engine to change it.",
            ));
        }
        let yes = call.flag("yes") == Some(true);
        // Writing the user's settings changes what the engine serves: a
        // local person's act, never an agent's.
        if yes && call.caller.is_agent {
            return Err(codes::policy(
                codes::PERSON_REQUIRED,
                "Writing the user's settings changes which kinds of system the engine works with, so it is a person's act, never an agent's.",
                format!(
                    "Ask the person to run `anything2mcp setup --packs {} --yes` at a terminal.",
                    names.join(",")
                ),
            ));
        }
        let file = kernel
            .paths()
            .config
            .join(crate::settings::SETTINGS_FILE_NAME);
        let (target, shown) = (file.clone(), value.clone());
        let (before, written) = off_thread(move || {
            let (before, edited) = edited(&target, &shown)?;
            let same = before.as_ref() == Some(&json!(shown));
            let written = yes && !same;
            if written {
                write_whole(&target, &edited)?;
            }
            Ok((before, written))
        })
        .await?;
        let change = match &before {
            None => "added",
            Some(old) if *old == json!(value) => "same",
            Some(_) => "replaced",
        };
        let mut output = Output::ok(json!({
            "packs": listed,
            "setting": line_of(&value),
            "file": file.display().to_string(),
            "before": before,
            "change": change,
            "written": written,
        }));
        if written {
            output = output.warn(
                "The setting takes effect at the next start of the engine: stop it with `anything2mcp engine stop` once no run is in hand.",
            );
        } else if change != "same" {
            let mut input = call.input.clone();
            input.insert("yes".to_owned(), json!(true));
            output = output.then(Next::new(
                "setup.run",
                Json::Object(input),
                "to write the setting shown, once the person has read it",
            ));
        }
        Ok(output)
    }
);

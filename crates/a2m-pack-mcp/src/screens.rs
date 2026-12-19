//! Screen models over an upstream's UI-tree read tool (decision 0539): the
//! `screens/` file kind for surfaces of the kind `mcp`, its compiled
//! section, the reading of a returned tree, its structural fingerprint, and
//! the strict match of a locator.
//!
//! Locators live here and nowhere else (rule 8). A locator is a role and a
//! name, both exact, with a resource id and a position among the matches
//! when the model gives them; never text near it, never a place on the
//! screen. The fingerprint is computed here, from the tree the read tool
//! returned, and never taken from what the upstream says of its own version.

use std::collections::{BTreeMap, BTreeSet};

use a2m_core::{Digest, FileKindName, LintCode, PackPayload, SurfaceKind};
use a2m_files::{
    CompiledSection, DefinedName, Diagnostic, Diagnostics, Doc, ExprSite, FileKind, JsonSchema,
    KindContext, Located, Place, RelPath, Stage,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::json::{digest_text, parse_digest, write_canonical};
use crate::names;

/// The file kind `screen`, in the folder `screens/`.
pub const SCREEN_KIND: FileKindName = FileKindName::fixed("screen");
/// The format of the compiled screen section.
pub(crate) const SCREEN_FORMAT: u16 = 1;
/// The most nodes of a tree the pack reads; a larger tree is not a screen
/// the pack can check.
pub(crate) const MAX_NODES: usize = 20_000;
/// The deepest a tree may nest.
pub(crate) const MAX_DEPTH: usize = 128;
/// The highest position among a locator's matches a model may name.
const MAX_NTH: i64 = 1_000;

pub(crate) const SCREEN_INVALID: LintCode = LintCode::fixed("mcp.screen_invalid");

/// A strict locator: the role and the name exactly, the resource id when
/// given, and the position among the matches, in the order of the tree,
/// when given. It is sent to the upstream as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Locator {
    pub role: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nth: Option<u32>,
}

impl Locator {
    /// The locator as a tool's argument: `{role, name, resource_id?, nth?}`.
    pub(crate) fn to_json(&self) -> Json {
        let mut object = serde_json::Map::new();
        object.insert("role".to_owned(), Json::String(self.role.clone()));
        object.insert("name".to_owned(), Json::String(self.name.clone()));
        if let Some(resource_id) = &self.resource_id {
            object.insert("resource_id".to_owned(), Json::String(resource_id.clone()));
        }
        if let Some(nth) = self.nth {
            object.insert("nth".to_owned(), Json::from(nth));
        }
        Json::Object(object)
    }

    fn matches(&self, node: &Node) -> bool {
        node.role == self.role
            && node.name == self.name
            && self
                .resource_id
                .as_ref()
                .is_none_or(|wanted| node.resource_id.as_ref() == Some(wanted))
    }

    /// Whether the locator names exactly one node of the tree: exactly one
    /// match with no position, or more matches than the position.
    pub(crate) fn holds(&self, found: usize) -> bool {
        match self.nth {
            None => found == 1,
            Some(nth) => usize::try_from(nth).is_ok_and(|nth| found > nth),
        }
    }
}

/// How a screen is read: the upstream tool, the step's arguments passed to
/// it by name, and the members of its structured result that lead to the
/// tree's root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScreenRead {
    pub tool: String,
    pub args: Vec<String>,
    pub tree: Vec<String>,
}

/// One screen, as the compiled target holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScreenModel {
    pub surface: String,
    pub read: ScreenRead,
    /// The structure the screen had when the model was written, as
    /// [`fingerprint`] gives it; `None` when the model pins none.
    pub fingerprint: Option<String>,
    pub elements: BTreeMap<String, Locator>,
}

/// The screens of a compiled target, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScreenSection {
    pub screens: BTreeMap<String, ScreenModel>,
}

impl ScreenSection {
    /// The pack's screen section of a published compiled target. A
    /// compiled target with no screen file has none.
    pub(crate) fn of(
        compiled_target: &a2m_core::CompiledTarget,
    ) -> Result<Self, a2m_core::Failure> {
        let found = compiled_target.packs.iter().find(|section| {
            section.pack == names::PACK
                && section.kind == SCREEN_KIND
                && section.surface_kind == names::SURFACE_KIND
        });
        match found {
            None => Ok(Self::default()),
            Some(section) if section.format == SCREEN_FORMAT => section.payload.decode(),
            Some(_) => Err(crate::codes::compiled_target_unreadable(
                "its screen section has a format this build does not read",
            )),
        }
    }
}

/// What a step that acts through a screen's element carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScreenUse {
    pub screen: String,
    pub element: String,
}

/// What a step of the kind `check_screen` carries: which surface, and the
/// screen and element the step after it acts through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckPayload {
    pub surface: String,
    #[serde(flatten)]
    pub at: ScreenUse,
}

/// One node of a returned tree, with only what the pack reads of it. The
/// bounds, any value, focus, and every other member are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub role: String,
    pub name: String,
    pub resource_id: Option<String>,
    pub parent_role: String,
}

/// Reads a returned tree in the order of the tree, depth first: each node
/// an object with `role` as text, `name` and `resource_id` as text when
/// present, and `children` a list when present. `None` for anything else,
/// or for a tree past [`MAX_NODES`] or [`MAX_DEPTH`].
pub(crate) fn read_tree(root: &Json) -> Option<Vec<Node>> {
    let mut nodes = Vec::new();
    let mut stack: Vec<(&Json, String, usize)> = vec![(root, String::new(), 1)];
    while let Some((value, parent_role, depth)) = stack.pop() {
        if depth > MAX_DEPTH || nodes.len() >= MAX_NODES {
            return None;
        }
        let object = value.as_object()?;
        let role = object.get("role")?.as_str()?.to_owned();
        let text = |key: &str| match object.get(key) {
            None | Some(Json::Null) => Some(None),
            Some(Json::String(text)) => Some(Some(text.clone())),
            Some(_) => None,
        };
        let name = text("name")?.unwrap_or_default();
        let resource_id = text("resource_id")?;
        let children = match object.get("children") {
            None | Some(Json::Null) => &[][..],
            Some(Json::Array(children)) => children.as_slice(),
            Some(_) => return None,
        };
        // Count pending siblings too, before copying the parent role for each child.
        let remaining = MAX_NODES - nodes.len() - 1;
        if children.len() > remaining.saturating_sub(stack.len()) {
            return None;
        }
        for child in children.iter().rev() {
            stack.push((child, role.clone(), depth + 1));
        }
        nodes.push(Node {
            role,
            name,
            resource_id,
            parent_role,
        });
    }
    Some(nodes)
}

/// The structural fingerprint of a tree: SHA-256 over the canonical JSON
/// of the sorted set of `[parent role, role, resource id or ""]` of its
/// nodes. Names, values, counts, order, bounds, and focus are left out, so
/// a clock's text, a list's length, and anything typed into a field do not
/// change it; a control added, removed, moved under another parent, or
/// given another role or resource id does.
#[must_use]
pub(crate) fn fingerprint(nodes: &[Node]) -> Digest {
    let shape: BTreeSet<(&str, &str, &str)> = nodes
        .iter()
        .map(|node| {
            (
                node.parent_role.as_str(),
                node.role.as_str(),
                node.resource_id.as_deref().unwrap_or_default(),
            )
        })
        .collect();
    let form = Json::Array(
        shape
            .into_iter()
            .map(|(parent, role, id)| serde_json::json!([parent, role, id]))
            .collect(),
    );
    let mut text = String::from("anything2mcp mcp screen structure 1\n");
    write_canonical(&mut text, &form);
    Digest::of(text.as_bytes())
}

/// The structural fingerprint of a UI tree as an upstream returns it, as
/// a screen model's `fingerprint` writes it (`sha256:` and 64 hexadecimal
/// characters); `None` for a tree the pack does not read.
#[must_use]
pub fn screen_fingerprint(tree: &Json) -> Option<String> {
    read_tree(tree).map(|nodes| digest_text(&fingerprint(&nodes)))
}

/// How many nodes of the tree the locator matches.
pub(crate) fn count(nodes: &[Node], locator: &Locator) -> usize {
    nodes.iter().filter(|node| locator.matches(node)).count()
}

fn locator_schema() -> JsonSchema {
    JsonSchema::object()
        .required("role", JsonSchema::text())
        .required("name", JsonSchema::text())
        .optional("resource_id", JsonSchema::text())
        .optional("nth", JsonSchema::int_between(0, MAX_NTH))
}

fn screen_schema() -> JsonSchema {
    JsonSchema::object()
        .required("screen", JsonSchema::name())
        .optional("surface", JsonSchema::surface())
        .required(
            "read",
            JsonSchema::object()
                .required("tool", JsonSchema::text())
                .optional("args", JsonSchema::list(JsonSchema::text()))
                .required("tree", JsonSchema::non_empty_list(JsonSchema::text())),
        )
        .optional("fingerprint", JsonSchema::text())
        .required("elements", JsonSchema::map_of(locator_schema()))
}

fn texts(doc: Option<&Located<Doc>>) -> Vec<String> {
    doc.map(|list| {
        list.items()
            .iter()
            .filter_map(|item| item.as_text().map(str::to_owned))
            .collect()
    })
    .unwrap_or_default()
}

fn problem(at: &Place, message: String, fix: &str) -> Diagnostic {
    Diagnostic::error(SCREEN_INVALID, Stage::Resolve, at, message, fix)
}

/// Reads one screen document, or says what is wrong with it.
fn screen_of(doc: &Located<Doc>, surface: &str, problems: &mut Diagnostics) -> Option<ScreenModel> {
    let read = doc.get("read")?;
    let fingerprint = match doc.get("fingerprint") {
        None => None,
        Some(stated) => {
            let text = stated.as_text().unwrap_or_default();
            match parse_digest(text) {
                Some(digest) => Some(digest_text(&digest)),
                None => {
                    problems.push(problem(
                        &stated.at,
                        "A screen's fingerprint is `sha256:` and 64 lowercase hexadecimal characters.".to_owned(),
                        "Copy the fingerprint a run of the step recorded as `screen_fingerprint`, or leave it out.",
                    ));
                    return None;
                }
            }
        }
    };
    let mut elements = BTreeMap::new();
    for entry in doc
        .get("elements")
        .map(Located::entries)
        .unwrap_or_default()
    {
        let at = &entry.value.at;
        let role = entry.value.text("role").unwrap_or_default();
        let name = entry.value.text("name").unwrap_or_default();
        let resource_id = entry.value.text("resource_id").map(str::to_owned);
        if role.trim().is_empty() || name.trim().is_empty() {
            problems.push(problem(
                at,
                format!(
                    "The element `{}` has an empty role or name; a locator matches both exactly, and an element with no name cannot be told apart from others of its role.",
                    crate::codes::shown(&entry.key.value)
                ),
                "Write the role and the name as the read tool reports them.",
            ));
            continue;
        }
        if resource_id
            .as_deref()
            .is_some_and(|id| id.trim().is_empty())
        {
            problems.push(problem(
                at,
                format!(
                    "The element `{}` has an empty resource id.",
                    crate::codes::shown(&entry.key.value)
                ),
                "Write the resource id as the read tool reports it, or leave it out.",
            ));
            continue;
        }
        elements.insert(
            entry.key.value.clone(),
            Locator {
                role: role.to_owned(),
                name: name.to_owned(),
                resource_id,
                nth: entry
                    .value
                    .get("nth")
                    .and_then(Located::as_int)
                    .and_then(|nth| u32::try_from(nth).ok()),
            },
        );
    }
    Some(ScreenModel {
        surface: surface.to_owned(),
        read: ScreenRead {
            tool: read.text("tool").unwrap_or_default().to_owned(),
            args: texts(read.get("args")),
            tree: texts(read.get("tree")),
        },
        fingerprint,
        elements,
    })
}

/// The file kind `screen`, in the folder `screens/`, for `mcp` surfaces.
pub(crate) struct ScreenKind {
    schema: JsonSchema,
    kinds: Vec<SurfaceKind>,
}

impl ScreenKind {
    pub(crate) fn new() -> Self {
        Self {
            schema: screen_schema(),
            kinds: vec![names::SURFACE_KIND],
        }
    }
}

impl FileKind for ScreenKind {
    fn name(&self) -> FileKindName {
        SCREEN_KIND
    }

    fn surface_kinds(&self) -> &[SurfaceKind] {
        &self.kinds
    }

    fn folder(&self) -> &str {
        "screens"
    }

    fn schema(&self) -> &JsonSchema {
        &self.schema
    }

    /// A screen model reads; whether a step through it writes is its
    /// tool's effect in the mapping.
    fn writes(&self, _doc: &Located<Doc>) -> bool {
        false
    }

    fn names(&self, doc: &Located<Doc>) -> Vec<Located<DefinedName>> {
        doc.get("screen")
            .and_then(|name| {
                name.as_text().map(|text| {
                    Located::new(
                        DefinedName {
                            name: text.to_owned(),
                        },
                        name.at.clone(),
                    )
                })
            })
            .into_iter()
            .collect()
    }

    fn expressions(&self, _doc: &Located<Doc>) -> Vec<ExprSite> {
        Vec::new()
    }

    fn compile(
        &self,
        docs: &[Located<Doc>],
        cx: &KindContext<'_>,
    ) -> Result<CompiledSection, Diagnostics> {
        let mut section = ScreenSection::default();
        let mut problems = Diagnostics::new();
        for doc in docs {
            let Some(surface) = cx.surface_of(doc) else {
                continue;
            };
            let name = doc.text("screen").unwrap_or_default().to_owned();
            if let Some(screen) = screen_of(doc, surface.name.as_str(), &mut problems) {
                section.screens.insert(name, screen);
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        PackPayload::encode(&section)
            .map(|payload| CompiledSection {
                format: SCREEN_FORMAT,
                payload,
            })
            .map_err(|failure| {
                Diagnostics::from(problem(
                    &Place::start_of(&RelPath::target_file()),
                    failure.message().to_owned(),
                    "Keep every value of a screen text, a whole number, or a list of text.",
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn tree(clock: &str, lines: usize, extra: Option<Json>) -> Json {
        let mut children = vec![
            json!({"role": "text", "name": clock, "resource_id": "clock"}),
            json!({"role": "list", "resource_id": "lines", "children":
                (0..lines).map(|n| json!({"role": "list_item", "name": format!("Line {n}")})).collect::<Vec<_>>()}),
            json!({"role": "button", "name": "Submit", "resource_id": "submit", "bounds": {"x": 1}}),
        ];
        children.extend(extra);
        json!({"role": "window", "name": "Order", "children": children})
    }

    #[test]
    fn the_fingerprint_leaves_out_names_counts_and_bounds_and_sees_a_new_control() {
        let one = screen_fingerprint(&tree("09:00:01", 1, None)).unwrap();
        assert_eq!(one, screen_fingerprint(&tree("09:00:02", 3, None)).unwrap());
        let added = json!({"role": "button", "name": "Print", "resource_id": "print"});
        assert_ne!(
            one,
            screen_fingerprint(&tree("09:00:01", 1, Some(added))).unwrap()
        );
        let moved =
            json!({"role": "list", "children": [{"role": "button", "resource_id": "submit"}]});
        assert_ne!(
            one,
            screen_fingerprint(&tree("09:00:01", 1, Some(moved))).unwrap()
        );
        assert!(one.starts_with("sha256:") && one.len() == 71);
    }

    #[test]
    fn a_locator_matches_role_name_and_resource_id_exactly() {
        let nodes = read_tree(&tree("x", 2, None)).unwrap();
        let submit = Locator {
            role: "button".to_owned(),
            name: "Submit".to_owned(),
            resource_id: Some("submit".to_owned()),
            nth: None,
        };
        assert_eq!(count(&nodes, &submit), 1);
        let other_case = Locator {
            name: "submit".to_owned(),
            ..submit.clone()
        };
        assert_eq!(count(&nodes, &other_case), 0);
        let other_id = Locator {
            resource_id: Some("send".to_owned()),
            ..submit.clone()
        };
        assert_eq!(count(&nodes, &other_id), 0);
        let items = Locator {
            role: "list_item".to_owned(),
            name: "Line 1".to_owned(),
            resource_id: None,
            nth: None,
        };
        assert_eq!(count(&nodes, &items), 1);
        assert!(submit.holds(1) && !submit.holds(0) && !submit.holds(2));
        let second = Locator {
            nth: Some(1),
            ..submit
        };
        assert!(second.holds(2) && !second.holds(1));
    }

    #[test]
    fn a_tree_the_pack_does_not_read_is_none() {
        assert!(read_tree(&json!({"name": "no role"})).is_none());
        assert!(read_tree(&json!({"role": "window", "children": {}})).is_none());
        assert!(read_tree(&json!({"role": "window", "name": 3})).is_none());
        let mut deep = json!({"role": "leaf"});
        for _ in 0..MAX_DEPTH {
            deep = json!({"role": "pane", "children": [deep]});
        }
        assert!(read_tree(&deep).is_none());
        let wide = json!({"role": "list", "children": vec![json!({"role": "item"}); MAX_NODES]});
        assert!(read_tree(&wide).is_none());
        let exact = json!({"role": "list", "children": vec![json!({"role": "item"}); MAX_NODES - 1]});
        assert_eq!(read_tree(&exact).map(|nodes| nodes.len()), Some(MAX_NODES));
    }
}

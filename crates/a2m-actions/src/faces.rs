//! What every face is generated from: for each face of each action, its
//! complete description as data.
//!
//! The product crate builds its command tree from [`command_faces`];
//! `a2m-mcp` answers a tool list from [`mcp_tools`]; `a2m-api` builds its
//! router and its OpenAPI document from [`rest_routes`]; the SDK generator
//! reads [`sdk_methods`]. None of them writes a face by hand, and none
//! branches on what a response holds: [`McpResultFace::of`] is the one
//! rendering of a response for the MCP face.

use a2m_core::EffectClass;
use serde_json::{Value as Json, json};

use crate::def::{ActionDef, BuiltInToolset, Effect, FieldType, RunsIn};
use crate::dispatch::Response;
use crate::registry::ActionRegistry;

/// The program's name, as the first word of every command.
pub const PROGRAM: &str = "anything2mcp";
/// What the name of every built-in MCP tool starts with.
pub const TOOL_PREFIX: &str = "a2m_";
/// What the path of every REST route starts with.
pub const REST_PREFIX: &str = "/api/v1";

/// One argument of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandArg {
    /// The input field it fills.
    pub field: String,
    /// The flag, such as `--target`. Empty for the positional argument.
    pub flag: String,
    /// Whether it is given without a flag.
    pub positional: bool,
    /// Whether it must be given.
    pub required: bool,
    /// Its type, in a word: `text`, `number`, `flag`, `word`, `list`,
    /// `map`, or `value`. A `flag` takes no value; a `list` may be repeated;
    /// a `map` and a `value` take JSON.
    pub ty: &'static str,
    /// The words allowed, for a `word`.
    pub choices: Vec<String>,
    /// What it is.
    pub help: String,
    /// For a `flag`: the field that standard input fills when the flag is
    /// given. The command then reads standard input to its end, removes one
    /// line ending from the end, sends the text as that field, and does not
    /// send the flag. `None` for every other argument.
    pub stdin_for: Option<String>,
}

/// The command face of one action: `anything2mcp <noun> <verb>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandFace {
    /// The action.
    pub action: String,
    /// The first word after the program's name.
    pub noun: String,
    /// The second.
    pub verb: String,
    /// The usage line.
    pub usage: String,
    /// The help text.
    pub help: String,
    /// The arguments, the positional one first.
    pub args: Vec<CommandArg>,
    /// Whether the client end carries the action out itself.
    pub client: bool,
    /// Whether the action may take long, as [`ActionDef::long_running`]
    /// says.
    pub long_running: bool,
    /// How a long-running action's answer is followed, as
    /// [`ActionDef::follow_note`] says; `None` for every other action.
    pub follow_note: Option<&'static str>,
}

/// The command face of one action.
#[must_use]
pub fn command_faces_of(def: &ActionDef) -> CommandFace {
    let mut args: Vec<CommandArg> = def
        .input
        .fields
        .iter()
        // The command line carries an idempotency key in its own flag for
        // every command, and the dispatcher takes the key from beside the
        // input as well as from inside it. A second flag of the same name
        // would be taken for the first.
        .filter(|field| field.name != crate::dispatch::KEY_FIELD)
        .map(|field| CommandArg {
            field: field.name.clone(),
            flag: if field.positional {
                String::new()
            } else {
                format!("--{}", field.name.replace('_', "-"))
            },
            positional: field.positional,
            required: field.required,
            ty: field.ty.as_str(),
            choices: match &field.ty {
                FieldType::Word(words) => words.iter().map(|word| (*word).to_owned()).collect(),
                _ => Vec::new(),
            },
            help: field.help.clone(),
            stdin_for: field.stdin_for.clone(),
        })
        .collect();
    args.sort_by_key(|arg| !arg.positional);
    let mut usage = format!("{PROGRAM} {} {}", def.name.noun(), def.name.verb());
    for arg in &args {
        let shown = if arg.positional {
            format!("<{}>", arg.field)
        } else if arg.ty == "flag" {
            arg.flag.clone()
        } else {
            format!("{} <{}>", arg.flag, arg.ty)
        };
        if arg.required {
            usage.push_str(&format!(" {shown}"));
        } else {
            usage.push_str(&format!(" [{shown}]"));
        }
    }
    CommandFace {
        action: def.name.to_string(),
        noun: def.name.noun().to_owned(),
        verb: def.name.verb().to_owned(),
        usage,
        help: def.summary.clone(),
        args,
        client: def.runs_in == RunsIn::Client,
        long_running: def.long_running,
        follow_note: def.follow_note(),
    }
}

/// The command face of every action that has one, in catalog order.
#[must_use]
pub fn command_faces(registry: &ActionRegistry) -> Vec<CommandFace> {
    registry
        .iter()
        .filter(|def| def.faces.command)
        .map(command_faces_of)
        .collect()
}

/// The annotations of an MCP tool, set from the action's effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolAnnotationsFace {
    /// The tool changes nothing.
    pub read_only: bool,
    /// The tool may overwrite or remove what was there: `false` only for a
    /// read and for a change that only adds (decision 0523).
    pub destructive: bool,
    /// Calling it again with the same input changes nothing more.
    pub idempotent: bool,
    /// The tool reaches a system outside the engine.
    pub open_world: bool,
}

/// The MCP face of one action: the tool `a2m_<noun>_<verb>`.
#[derive(Debug, Clone, PartialEq)]
pub struct McpToolFace {
    /// The tool's name.
    pub name: String,
    /// The action it is.
    pub action: String,
    /// A title for people.
    pub title: String,
    /// The description: the action's summary, whose first 240 characters
    /// are enough to choose the tool, then how a result arrives.
    pub description: String,
    /// The input schema, as a JSON Schema document.
    pub input_schema: Json,
    /// The output schema, as a JSON Schema document: sent in a tool list,
    /// and what the structured content of every success fits (decision
    /// 0523).
    pub output_schema: Json,
    /// The annotations.
    pub annotations: ToolAnnotationsFace,
}

/// How every built-in tool's result arrives, said once in each description.
const RESULT_NOTE: &str = "A success carries structured content that fits the output schema, and the same JSON as text. A failure carries one JSON object as text: class, code, message, fix, and retry_safe.";

/// The name of the MCP tool of an action.
#[must_use]
pub fn tool_name(def: &ActionDef) -> String {
    format!("{TOOL_PREFIX}{}_{}", def.name.noun(), def.name.verb())
}

/// The MCP face of one action.
#[must_use]
pub fn mcp_tool(def: &ActionDef) -> McpToolFace {
    McpToolFace {
        name: tool_name(def),
        action: def.name.to_string(),
        title: format!("{} {}", def.name.noun(), def.name.verb()),
        description: format!("{} {RESULT_NOTE}", def.summary),
        input_schema: def.input.schema.to_json(),
        output_schema: def.output.to_json(),
        annotations: annotations_of(def),
    }
}

/// The annotations of an action's tool, in the protocol's sense (decision
/// 0523): read-only for a read; destructive for anything else, since a
/// change may overwrite or remove, unless the action is declared to only
/// add; idempotent for a read; open-world for an action that reaches a
/// system outside the engine, which calls a published tool or observes a
/// system. Every other action works on the engine's own records and the
/// project's files.
fn annotations_of(def: &ActionDef) -> ToolAnnotationsFace {
    let read_only = def.fixed_effect() == Some(EffectClass::Read);
    ToolAnnotationsFace {
        read_only,
        destructive: !read_only && !(def.additive && def.effect != Effect::OfTool),
        idempotent: read_only,
        open_world: def.effect == Effect::OfTool || def.shape == crate::def::Shape::Observe,
    }
}

/// The tools a built-in toolset lists up front, in catalog order. Every
/// other action is reached through `a2m_action_run`.
#[must_use]
pub fn mcp_tools(registry: &ActionRegistry, toolset: BuiltInToolset) -> Vec<McpToolFace> {
    registry
        .toolset(toolset)
        .into_iter()
        .filter(|def| def.faces.mcp)
        .map(mcp_tool)
        .collect()
}

impl ActionRegistry {
    /// The action whose MCP tool has this name. A tool name that is not an
    /// action's is a target's tool, which `tool.call` runs.
    #[must_use]
    pub fn by_tool_name(&self, name: &str) -> Option<&ActionDef> {
        name.strip_prefix(TOOL_PREFIX)?;
        self.iter()
            .find(|def| def.faces.mcp && tool_name(def) == name)
    }
}

/// A response as the MCP face returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct McpResultFace {
    /// Whether the result is marked as an error.
    pub is_error: bool,
    /// The structured content: the result of a success, which fits the
    /// tool's output schema. None for a failure.
    pub structured: Option<Json>,
    /// The one text item: the same JSON as the structured content, or, for
    /// a failure, its class, code, message, fix, and whether a retry is
    /// safe, as one compact JSON object.
    pub text: String,
}

impl McpResultFace {
    /// The rendering of a response. It reads `ok`, `result`, and `error`,
    /// and branches on nothing else.
    #[must_use]
    pub fn of(response: &Response) -> Self {
        Self::rendered(response, true)
    }

    /// The same rendering for a caller on `toolset`: where the toolset
    /// does not list the tool of the following action, `next` names
    /// `a2m_action_run` with the action as its argument, so that a caller
    /// is never pointed at a tool its list does not hold.
    #[must_use]
    pub fn of_in(response: &Response, registry: &ActionRegistry, toolset: BuiltInToolset) -> Self {
        let listed = response.next.as_ref().is_none_or(|next| {
            registry
                .toolset(toolset)
                .iter()
                .any(|def| def.name.as_str() == next.action)
        });
        Self::rendered(response, listed)
    }

    fn rendered(response: &Response, next_is_listed: bool) -> Self {
        match (&response.error, &response.result) {
            (Some(error), result) => {
                // A run that failed names itself, and what the system said
                // is shown in a field of its own, apart from the sentence
                // (decision 0176): the result is dropped, so both are
                // carried into the error's object.
                let mut shown = error.to_json();
                if let Some(result) = result {
                    if let Some(run) = result.get("run_id") {
                        shown["run_id"] = run.clone();
                    }
                    if let Some(said) = result
                        .get("failure")
                        .and_then(|failure| failure.get("said"))
                    {
                        shown["said"] = said.clone();
                    }
                }
                Self {
                    is_error: true,
                    structured: None,
                    text: shown.to_string(),
                }
            }
            (None, Some(result)) => {
                // The most useful following call travels inside the result
                // (spec section 221): every output schema admits `next`.
                let mut result = result.clone();
                if let (Some(next), Json::Object(map)) = (&response.next, &mut result)
                    && !map.contains_key("next")
                {
                    map.insert(
                        "next".to_owned(),
                        if next_is_listed {
                            next.to_result_json()
                        } else {
                            next.through_action_run()
                        },
                    );
                }
                Self {
                    is_error: false,
                    text: result.to_string(),
                    structured: Some(result),
                }
            }
            (None, None) => Self {
                is_error: false,
                structured: Some(json!({})),
                text: "{}".to_owned(),
            },
        }
    }
}

/// An MCP resource template of one action (decision 0478): what
/// `resources/templates/list` gives, and what `resources/read` of a URI it
/// matches dispatches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpResourceFace {
    /// The action a read of the resource dispatches.
    pub action: String,
    /// The template, as RFC 6570 writes it: the URI with `{field}` for a
    /// field of one segment, then `{?field,...}` for the fields its query
    /// may give.
    pub uri_template: String,
    /// A short name, the action's.
    pub name: String,
    /// A title for people.
    pub title: String,
    /// What a read of it gives: the action's summary.
    pub description: String,
    /// What its one item of contents is: always JSON, the action's result.
    pub mime_type: &'static str,
}

/// What every resource's contents are: the JSON of its action's result.
pub const RESOURCE_MIME_TYPE: &str = "application/json";

/// The MCP resource template of one action, when it has one.
#[must_use]
pub fn mcp_resource(def: &ActionDef) -> Option<McpResourceFace> {
    let template = def.resource?;
    let mut uri_template = template.uri.to_owned();
    if !template.query.is_empty() {
        uri_template.push_str(&format!("{{?{}}}", template.query.join(",")));
    }
    Some(McpResourceFace {
        action: def.name.to_string(),
        uri_template,
        name: def.name.to_string(),
        title: template.title.to_owned(),
        description: def.summary.clone(),
        mime_type: RESOURCE_MIME_TYPE,
    })
}

/// The resource templates of every action that has one, in catalog order,
/// for every toolset alike: a resource is read by the action's rights,
/// checked at the read, as a tool is called by them.
#[must_use]
pub fn mcp_resources(registry: &ActionRegistry) -> Vec<McpResourceFace> {
    registry
        .iter()
        .filter(|def| def.faces.mcp)
        .filter_map(mcp_resource)
        .collect()
}

/// Whether a part of a URI is one this face takes: unreserved characters
/// only, so that nothing is decoded and no segment holds a `/`.
fn plain_part(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
}

impl ActionRegistry {
    /// The action a resource's URI is read with, and the input the URI
    /// fills: each `{field}` of the template from its one segment, as text,
    /// and each query field as the field's type takes it. A URI that no
    /// template matches exactly, that names a query field twice or one the
    /// template does not take, or whose parts hold anything but unreserved
    /// characters, is no resource (rule 7): nothing is decoded or guessed.
    #[must_use]
    pub fn by_resource_uri(
        &self,
        uri: &str,
    ) -> Option<(&ActionDef, serde_json::Map<String, Json>)> {
        let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
        self.iter().filter(|def| def.faces.mcp).find_map(|def| {
            let template = def.resource?;
            let mut input = serde_json::Map::new();
            let wanted: Vec<&str> = template.uri.split('/').collect();
            let given: Vec<&str> = path.split('/').collect();
            if wanted.len() != given.len() {
                return None;
            }
            for (want, part) in wanted.iter().zip(&given) {
                match want
                    .strip_prefix('{')
                    .and_then(|rest| rest.strip_suffix('}'))
                {
                    Some(field) => {
                        if !plain_part(part) {
                            return None;
                        }
                        input.insert(field.to_owned(), json!(part));
                    }
                    None if want == part => {}
                    None => return None,
                }
            }
            for pair in query.split('&').filter(|pair| !pair.is_empty()) {
                let (name, value) = pair.split_once('=')?;
                if !template.query.contains(&name) || input.contains_key(name) || !plain_part(value)
                {
                    return None;
                }
                let field = def.input.field(name)?;
                let value = match field.ty {
                    FieldType::Int { .. } => json!(value.parse::<i64>().ok()?),
                    FieldType::Bool => json!(value.parse::<bool>().ok()?),
                    _ => json!(value),
                };
                input.insert(name.to_owned(), value);
            }
            Some((def, input))
        })
    }
}

/// One REST route of an action.
#[derive(Debug, Clone, PartialEq)]
pub struct RestRouteFace {
    /// `GET` or `POST`.
    pub method: &'static str,
    /// The full path. `{field}` stands for an input field taken from the
    /// path.
    pub path: String,
    /// The action it dispatches.
    pub action: String,
    /// Whether this is a resource-shaped alias beside the action's own
    /// route.
    pub alias: bool,
    /// The input fields taken from the path. The rest come from the query
    /// of a `GET`, or the JSON body of a `POST`.
    pub path_fields: Vec<String>,
    /// Whether the action has an SDK method: it has an SDK face
    /// (`faces.sdk`) and a handler ([`ActionDef::built`]), so an action that
    /// answers `action_not_built` has none until it is built (decision 0437,
    /// point 5). The API description carries it as `x-sdk`, so the
    /// generators of the clients, which read the description, write no
    /// method for an action without one.
    pub sdk: bool,
    /// One line for the API description.
    pub summary: String,
    /// The input schema, as a JSON Schema document.
    pub input_schema: Json,
    /// The output schema, as a JSON Schema document.
    pub output_schema: Json,
}

/// Every REST route, in catalog order: the action's own route, then its
/// alias when it declares one.
#[must_use]
pub fn rest_routes(registry: &ActionRegistry) -> Vec<RestRouteFace> {
    let mut routes = Vec::new();
    for def in registry.iter().filter(|def| def.faces.rest) {
        let face = |method, path: String, alias, path_fields| RestRouteFace {
            method,
            path,
            action: def.name.to_string(),
            alias,
            path_fields,
            sdk: has_sdk_method(def),
            summary: def.summary.clone(),
            input_schema: def.input.schema.to_json(),
            output_schema: def.output.to_json(),
        };
        routes.push(face(
            "POST",
            format!("{REST_PREFIX}/actions/{}", def.name),
            false,
            Vec::new(),
        ));
        if let Some(alias) = def.rest_alias {
            let fields = alias
                .path
                .split('/')
                .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
                .map(str::to_owned)
                .collect();
            routes.push(face(
                alias.method,
                format!("{REST_PREFIX}{}", alias.path),
                true,
                fields,
            ));
        }
    }
    routes
}

/// The SDK face of one action: `client.<noun>.<verb>()`.
#[derive(Debug, Clone, PartialEq)]
pub struct SdkMethodFace {
    /// The action.
    pub action: String,
    /// The name space on the client: the noun.
    pub namespace: String,
    /// The method: the verb.
    pub method: String,
    /// The documentation line.
    pub doc: String,
    /// The parameters, as the command face has them.
    pub params: Vec<CommandArg>,
    /// The input schema, as a JSON Schema document.
    pub input_schema: Json,
    /// The output schema, as a JSON Schema document.
    pub output_schema: Json,
}

/// Whether an action has a method in the clients: an SDK face and a
/// handler. An action with no handler is described with `x-sdk: false` and
/// gains its method when it gains a handler (decision 0437, point 5).
#[must_use]
pub const fn has_sdk_method(def: &ActionDef) -> bool {
    def.faces.sdk && def.built()
}

/// The SDK method of every action that has one, in catalog order: an
/// action with an SDK face and a handler ([`has_sdk_method`]).
#[must_use]
pub fn sdk_methods(registry: &ActionRegistry) -> Vec<SdkMethodFace> {
    registry
        .iter()
        .filter(|def| has_sdk_method(def))
        .map(|def| SdkMethodFace {
            action: def.name.to_string(),
            namespace: def.name.noun().to_owned(),
            method: def.name.verb().to_owned(),
            doc: def.summary.clone(),
            params: command_faces_of(def).args,
            input_schema: def.input.schema.to_json(),
            output_schema: def.output.to_json(),
        })
        .collect()
}

/// One step of a shortcut: an action, and the input field the shortcut's
/// own argument fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutStep {
    /// The action.
    pub action: &'static str,
    /// The field of the action that takes the shortcut's argument.
    pub argument: Option<&'static str>,
}

/// A flag a shortcut takes beside its one argument: the field of one of its
/// steps that the flag's value fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutOption {
    /// The flag, without its dashes.
    pub flag: &'static str,
    /// The step's action that takes the value.
    pub action: &'static str,
    /// The field of that action.
    pub field: &'static str,
    /// When given, the field is a map and the value is put in it under
    /// this key, as `spec.import` hands its file under `description`.
    pub key: Option<&'static str>,
    /// What the flag takes, in a sentence.
    pub does: &'static str,
}

/// A single-word command for people: a fixed list of actions, as data. It
/// adds no behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    /// The word.
    pub word: &'static str,
    /// What it does, in a sentence.
    pub does: &'static str,
    /// The actions, in order. Empty for `init`, which the command carries
    /// out itself (decision 0164).
    pub steps: &'static [ShortcutStep],
    /// The flags it takes beside its one argument, each filling one field
    /// of one step. Without them, a shortcut of several actions takes no
    /// flag.
    pub options: &'static [ShortcutOption],
}

impl Shortcut {
    /// Whether this shortcut is offered where `built` says which actions
    /// have a handler: only when every one of its steps is built (decision
    /// 0456), so that no shortcut stops before a step that is not. `init`,
    /// which has no step, always is. A shortcut whose last step gains a
    /// handler is offered from then on, with no other change.
    #[must_use]
    pub fn offered_where(&self, built: impl Fn(&str) -> bool) -> bool {
        self.steps.iter().all(|step| built(step.action))
    }

    /// Whether this shortcut is offered on an engine whose registry is
    /// `registry`.
    #[must_use]
    pub fn offered(&self, registry: &ActionRegistry) -> bool {
        self.offered_where(|action| registry.find(action).is_some_and(ActionDef::built))
    }
}

/// The shortcuts offered with the actions `registry` holds, in the order of
/// the action catalog: the command tree, its help, and its completions hold
/// these and no other.
#[must_use]
pub fn shortcuts_offered(registry: &ActionRegistry) -> Vec<&'static Shortcut> {
    SHORTCUTS
        .iter()
        .filter(|shortcut| shortcut.offered(registry))
        .collect()
}

const fn step(action: &'static str, argument: Option<&'static str>) -> ShortcutStep {
    ShortcutStep { action, argument }
}

/// Every shortcut defined, in the order of the action catalog. Only those
/// whose every step is built are offered ([`shortcuts_offered`]).
pub const SHORTCUTS: &[Shortcut] = &[
    Shortcut {
        word: "init",
        does: "Make the folder it is run in, or the one `--project` names, a project: write the project file `anything2mcp.toml`, the guidance for agents as `AGENTS.md` (the page `docs get guidance` prints), the `targets` folder, and a `.gitignore`, each only where it is not there yet; what is there is kept. Run it first, in a folder of your own.",
        steps: &[],
        options: &[],
    },
    Shortcut {
        word: "add",
        does: "Register a target, scout it, and show the report, which says which read to try next and asks for a sign-in only where a read waits for one.",
        steps: &[
            step("target.add", Some("name")),
            step("scout.run", Some("target")),
            step("scout.report", Some("target")),
        ],
        options: &[
            ShortcutOption {
                flag: "address",
                action: "target.add",
                field: "address",
                key: None,
                does: "Where the system is reached; given with `--kind`.",
            },
            ShortcutOption {
                flag: "kind",
                action: "target.add",
                field: "kind",
                key: None,
                does: "The kind of the surface at `--address`.",
            },
            ShortcutOption {
                flag: "description",
                action: "scout.run",
                field: "files",
                key: Some("description"),
                does: "A description the system publishes about itself, as a file of the project's `inputs` folder, such as `inputs/example-openapi.json`; the scout drafts from it as `spec.import` does.",
            },
        ],
    },
    Shortcut {
        word: "learn",
        does: "Ask for a capture of your person's own use of a target, and give the page where they begin and end it. Once they have used the system, `capture stop` says how it ended and scouts what it found.",
        steps: &[step("capture.start", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "lint",
        does: "Lint and compile a target's drafts.",
        steps: &[step("draft.lint", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "try",
        does: "Run a draft binding in the sandbox.",
        steps: &[step("draft.try", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "test",
        does: "Run the publish gates.",
        steps: &[step("test.run", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "ready",
        does: "Record the offline test and fixture of every drafted read that was tried, promote its first binding, run the publish gates, and ask a person to publish.",
        steps: &[step("draft.ready", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "publish",
        does: "Submit a version for review, then wait for a person.",
        steps: &[step("publish.request", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "status",
        does: "The target's build state and the next action.",
        steps: &[step("target.status", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "call",
        does: "Call an operation.",
        steps: &[step("tool.call", Some("tool"))],
        options: &[],
    },
    Shortcut {
        word: "run",
        does: "Run a pipeline.",
        steps: &[step("tool.call", Some("tool"))],
        options: &[],
    },
    Shortcut {
        word: "diff",
        does: "Compare two versions.",
        steps: &[step("version.diff", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "bundle",
        does: "Pack a version into a signed file.",
        steps: &[step("version.bundle", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "rollback",
        does: "Make an earlier version current.",
        steps: &[step("version.rollback", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "migrate",
        does: "Recompile stored sources for a newer engine.",
        steps: &[step("version.migrate", Some("target"))],
        options: &[],
    },
    Shortcut {
        word: "connect",
        does: "Write the configuration for an MCP client.",
        steps: &[step("client.connect", Some("client"))],
        options: &[],
    },
    Shortcut {
        word: "setup",
        does: "Choose which kinds of system to work with, and write the setting after showing it.",
        steps: &[step("setup.run", None)],
        options: &[],
    },
    Shortcut {
        word: "doctor",
        does: "Check this machine and print fixes.",
        steps: &[step("doctor.run", None)],
        options: &[],
    },
    Shortcut {
        word: "docs",
        does: "A built-in reference page.",
        steps: &[step("docs.get", Some("topic"))],
        options: &[],
    },
    Shortcut {
        word: "guide",
        does: "The guidance the MCP server gives an agent: `instructions`, or one of its prompts by name, such as `wrap_a_system`, in the same words; `--toolset` names the toolset (`build` when left out), and `--arguments` gives a prompt's arguments as JSON.",
        steps: &[step("docs.get", Some("topic"))],
        options: &[],
    },
];

/// The process commands: they start a long-lived role and are not actions.
pub const PROCESS_COMMANDS: &[&str] = &["serve", "runner", "stdio", "channel"];

/// The line a command prints for what the system itself said, apart from
/// the failure's sentence and its next step, marked as the system's words.
/// Every control character is shown as its escape, so that nothing the
/// system said can move the cursor, ring, or rewrite the line before it,
/// and a line break stays visible. The text, already redacted, is cut to
/// [`a2m_core::SAID_LONGEST`] characters, never inside a redaction mark.
#[must_use]
pub fn said_line(said: &str) -> String {
    format!(
        "The system said: \"{}\"",
        a2m_core::said_quoted(said, a2m_core::SAID_LONGEST)
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use crate::registry::ActionRegistry;

    use super::mcp_tool;

    /// Decision 0523: a built-in tool's hints are true in the protocol's
    /// sense. A read changes nothing; a change is destructive unless its
    /// action is declared to only add; and only a tool that calls a
    /// published tool or observes a system is open-world.
    #[test]
    fn a_built_in_tools_hints_are_true_in_the_protocols_sense() {
        let registry = ActionRegistry::kernel_only();
        let hints = |action: &str| mcp_tool(registry.find(action).unwrap()).annotations;

        let search = hints("tool.search");
        assert!(search.read_only && search.idempotent);
        assert!(!search.destructive && !search.open_world);

        // A change that may remove or overwrite what was there.
        for action in ["draft.delete", "draft.write", "grant.remove", "config.set"] {
            let change = hints(action);
            assert!(!change.read_only && change.destructive, "{action}");
            assert!(!change.open_world, "{action}");
        }
        // A change declared to only add.
        for action in ["target.wrap", "secret.request"] {
            assert!(!hints(action).destructive, "{action}");
            assert!(!hints(action).read_only, "{action}");
        }
        // Wrapping observes the system; calling a published tool reaches it.
        assert!(hints("target.wrap").open_world);
        let call = hints("tool.call");
        assert!(call.destructive && call.open_world && !call.read_only);
        // Every additive action changes something: a read is never marked.
        for def in registry.iter() {
            assert!(
                !def.additive || def.fixed_effect() != Some(a2m_core::EffectClass::Read),
                "{}",
                def.name
            );
        }
    }
}

//! The protocol: the methods this server answers, in both revisions.
//!
//! A request arrives here checked: it is one JSON-RPC request from a
//! caller the kernel let in, and the revision it is of is known. What is
//! served is small: the handshake and `ping` of revision 2025-11-25,
//! `server/discover` and `subscriptions/listen` of revision 2026-07-28,
//! and `tools/list`, `tools/call`, `resources/templates/list`,
//! `resources/list`, `resources/read`, `prompts/list`, and `prompts/get` in
//! both. Everything else is an unknown method.
//!
//! A result of the stateless revision says its type and names the server
//! in its `_meta`; a result of the handshake revision carries neither. A
//! tool call whose caller asked for progress is answered as a stream: its
//! progress, then its response. The progress of a call that starts or
//! continues a run is what the run does, read from the run's events; that
//! of any other call is what the runs it tells the door it waits for do.
//! Any other request is answered with one message.
//!
//! This layer is this crate's own (decision 0130). It names no outside
//! protocol library.

use std::sync::Arc;

use a2m_actions::RunTap;
use a2m_core::RunId;
use axum::http::StatusCode;
use serde_json::{Map, Value as Json, json};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::codes;
use crate::http::{Answer, error_message, rpc_error};
use crate::prompts;
use crate::resources;
use crate::settings::Revision;
use crate::tools::{Asker, Called, Core, Following, Follows, KEY_META, Rendered, Route, ToolEntry};

/// The name the server gives itself.
const SERVER_NAME: &str = "anything2mcp";
/// The key of the server's name and version in a result's `_meta`.
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";
/// How long a client may keep what discovery or a tool list said, in
/// milliseconds.
pub(crate) const TTL_MS: u64 = 60_000;
/// How long a message of a stream waits for its reader to take it. A
/// reader that keeps its connection open and reads nothing for this long
/// is treated as gone: what follows its call stops, and the dispatch,
/// which runs on a task of its own, goes on to its end.
pub(crate) const READER_PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);
fn server_info() -> Json {
    json!({"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")})
}

/// A capability is named only when it is served. Resources are read in
/// both revisions; only the stateless one subscribes to them, through
/// `subscriptions/listen` (decision 0478), and only it is told that a tool
/// list changed, on the same stream (decision 0524): the handshake
/// revision has no stream a notification could be sent on. Prompts are
/// served in both (decision 0496); their list never changes while the
/// server runs.
fn capabilities(stateless: bool) -> Json {
    if stateless {
        json!({"tools": {"listChanged": true}, "resources": {"subscribe": true}, "prompts": {}})
    } else {
        json!({"tools": {}, "resources": {}, "prompts": {}})
    }
}

/// The instructions of this endpoint's toolset, made from the guides and
/// the registry, so that every tool they name is one this toolset lists
/// and the fields they give `a2m_action_run` are its schema's (decisions
/// 0219 and 0496).
fn instructions(core: &Core) -> String {
    a2m_actions::instructions(core.kernel.actions(), core.builtin)
}

/// A result as the revision of its request wants it.
pub(crate) fn result(
    stateless: bool,
    mut body: Map<String, Json>,
    mut meta: Map<String, Json>,
) -> Json {
    if stateless {
        body.insert("resultType".to_owned(), json!("complete"));
        meta.insert(SERVER_INFO_KEY.to_owned(), server_info());
    }
    if !meta.is_empty() {
        body.insert("_meta".to_owned(), Json::Object(meta));
    }
    Json::Object(body)
}

pub(crate) fn response(id: &Json, result: Json) -> Json {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub(crate) fn object(value: Json) -> Map<String, Json> {
    match value {
        Json::Object(map) => map,
        _ => Map::new(),
    }
}

/// The answer to a method this server does not serve.
pub(crate) fn unknown_method(id: &Json) -> Answer {
    rpc_error(
        StatusCode::OK,
        id,
        codes::METHOD_NOT_FOUND,
        "Method not found",
        None,
    )
}

/// Serves one checked request.
pub(crate) async fn serve(
    core: &Arc<Core>,
    asker: Asker,
    message: &Json,
    method: &str,
    id: &Json,
    stateless: bool,
) -> Answer {
    let params = message.get("params").unwrap_or(&Json::Null);
    match (method, stateless) {
        ("initialize", _) => Answer::Message(StatusCode::OK, response(id, initialize(core))),
        // Gone from the stateless revision.
        ("ping", false) => Answer::Message(StatusCode::OK, response(id, json!({}))),
        ("server/discover", true) => Answer::Message(StatusCode::OK, response(id, discover(core))),
        ("tools/list", _) => list(core, &asker, params, id, stateless).await,
        ("tools/call", _) => call(core, asker, params, id, stateless).await,
        ("resources/templates/list", _) => resources::templates(core, id, stateless),
        ("resources/list", _) => resources::list(id, stateless),
        ("resources/read", _) => resources::read(core, &asker, params, id, stateless).await,
        ("prompts/list", _) => prompts::list(params, id, stateless),
        ("prompts/get", _) => prompts::get(core, params, id, stateless),
        ("subscriptions/listen", true) => resources::listen(core, asker, params, id).await,
        _ => unknown_method(id),
    }
}

/// The handshake, answered from settings: the handshake revision whatever
/// was asked, and no session.
fn initialize(core: &Core) -> Json {
    json!({
        "protocolVersion": Revision::Handshake.as_str(),
        "capabilities": capabilities(false),
        "serverInfo": server_info(),
        "instructions": instructions(core),
    })
}

fn discover(core: &Core) -> Json {
    let versions: Vec<&str> = core.settings.revisions.iter().map(|r| r.as_str()).collect();
    let body = object(json!({
        "supportedVersions": versions,
        "capabilities": capabilities(true),
        "serverInfo": server_info(),
        "instructions": instructions(core),
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    }));
    result(true, body, Map::new())
}

fn tool(entry: ToolEntry) -> Json {
    let notes = entry.annotations;
    let mut listed = json!({
        "name": entry.name,
        "title": entry.title,
        "description": entry.description,
        "inputSchema": entry.input_schema,
        "annotations": {
            "readOnlyHint": notes.read_only,
            "destructiveHint": notes.destructive,
            "idempotentHint": notes.idempotent,
            "openWorldHint": notes.open_world,
        },
    });
    if let Some(output) = entry.output_schema {
        listed["outputSchema"] = Json::Object(output);
    }
    if !entry.meta.is_empty() {
        listed["_meta"] = Json::Object(entry.meta);
    }
    listed
}

async fn list(core: &Core, asker: &Asker, params: &Json, id: &Json, stateless: bool) -> Answer {
    // A list is one page, so no cursor was ever issued.
    if params.get("cursor").is_some_and(|cursor| !cursor.is_null()) {
        return rpc_error(
            StatusCode::OK,
            id,
            codes::INVALID_PARAMS,
            "The cursor is not one this server issued.",
            None,
        );
    }
    let listed = match core.list(asker).await {
        Ok(listed) => listed,
        Err(error) => {
            return rpc_error(
                StatusCode::OK,
                id,
                codes::INTERNAL_ERROR,
                &error.message,
                Some(error.to_json()),
            );
        }
    };
    let tools: Vec<Json> = listed.tools.into_iter().map(tool).collect();
    let mut body = object(json!({"tools": tools}));
    if stateless {
        body.insert("ttlMs".to_owned(), json!(TTL_MS));
        // What a list holds is read as the caller, so it is the caller's.
        body.insert("cacheScope".to_owned(), json!("private"));
    }
    Answer::Message(
        StatusCode::OK,
        response(id, result(stateless, body, Map::new())),
    )
}

/// Counts a call whose caller went away before it was answered.
struct Waiting<'a> {
    core: &'a Core,
    answered: bool,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        if !self.answered {
            self.core.cancelled.send_modify(|count| *count += 1);
        }
    }
}

/// The message that answers a call: the result, or the protocol error for
/// a name that is no tool.
fn called(id: &Json, name: &str, outcome: Option<Called>, stateless: bool) -> Json {
    let rendered = match outcome {
        Some(Called::Answered(rendered)) => rendered,
        Some(Called::Unknown(said)) => {
            return error_message(
                id,
                codes::INVALID_PARAMS,
                &format!("Unknown tool: {name}"),
                said.map(|error| error.to_json()),
            );
        }
        None => {
            return error_message(
                id,
                codes::INTERNAL_ERROR,
                "The call ended without an answer.",
                None,
            );
        }
    };
    let Rendered { face, meta } = *rendered;
    let mut body = Map::new();
    body.insert(
        "content".to_owned(),
        json!([{"type": "text", "text": face.text}]),
    );
    // A failure carries text alone: structured content must fit the
    // tool's output schema, and a failure does not.
    if let (false, Some(structured)) = (face.is_error, face.structured) {
        body.insert("structuredContent".to_owned(), structured);
    }
    body.insert("isError".to_owned(), json!(face.is_error));
    response(id, result(stateless, body, meta))
}

async fn call(core: &Arc<Core>, asker: Asker, params: &Json, id: &Json, stateless: bool) -> Answer {
    // The shape of the name and the arguments was checked before the
    // request came here.
    let name = params["name"].as_str().unwrap_or_default().to_owned();
    let arguments = object(params["arguments"].clone());
    let token = match params.pointer("/_meta/progressToken") {
        None | Some(Json::Null) => None,
        Some(token) if token.is_string() || token.is_i64() || token.is_u64() => Some(token.clone()),
        Some(_) => {
            return rpc_error(
                StatusCode::OK,
                id,
                codes::INVALID_PARAMS,
                "A progress token is text or a whole number.",
                None,
            );
        }
    };
    // A key the caller gives so that the same call made again, after an
    // answer was lost, is the same run. The dispatcher checks its form.
    let key = match params.pointer("/_meta").and_then(|meta| meta.get(KEY_META)) {
        None | Some(Json::Null) => None,
        Some(Json::String(key)) => Some(key.clone()),
        Some(_) => {
            return rpc_error(
                StatusCode::OK,
                id,
                codes::INVALID_PARAMS,
                "An idempotency key is text.",
                None,
            );
        }
    };
    let Some(mut route) = core.route(&name, arguments) else {
        // No dispatch: the name can be no tool of this endpoint.
        return Answer::Message(
            StatusCode::OK,
            called(id, &name, Some(Called::Unknown(None)), stateless),
        );
    };
    route.key = key;
    let Some(token) = token else {
        // No progress was asked for: one message, when the call is done.
        let work = whole(core, route, None, asker);
        let mut waiting = Waiting {
            core,
            answered: false,
        };
        let outcome = work.await.ok();
        waiting.answered = true;
        return Answer::Message(StatusCode::OK, called(id, &name, outcome, stateless));
    };
    let (messages, stream) = mpsc::channel(4);
    let progress = Progress {
        messages,
        token,
        sent: 0,
    };
    let (core, id) = (Arc::clone(core), id.clone());
    tokio::spawn(async move {
        let mut progress = progress;
        match with_progress(&core, route, &asker, &mut progress).await {
            Some(outcome) => {
                let message = called(&id, &name, outcome, stateless);
                let _ = progress.send(message).await;
            }
            // The caller cancelled, or closed the stream: nothing more is
            // sent for this request.
            None => core.cancelled.send_modify(|count| *count += 1),
        }
    });
    Answer::Stream(stream)
}

/// One dispatch on a task of its own, to its end, whether or not the
/// caller waits for it: a closed stream never tears a dispatch in the
/// middle. The run it started is stopped with `a2m_run_cancel`. Given
/// `runs`, the call tells it each run it waits for before it answers.
fn whole(core: &Arc<Core>, route: Route, runs: Option<RunTap>, asker: Asker) -> JoinHandle<Called> {
    let core = Arc::clone(core);
    tokio::spawn(async move { core.call(route, runs, &asker).await })
}

/// The progress of one call, as it is sent: a rising count, and a sentence
/// of this server's own.
struct Progress {
    messages: mpsc::Sender<Json>,
    token: Json,
    sent: u64,
}

impl Progress {
    /// Sends one message of the stream. `false` when the caller has gone,
    /// or has read nothing for [`READER_PATIENCE`].
    async fn send(&self, message: Json) -> bool {
        matches!(
            tokio::time::timeout(READER_PATIENCE, self.messages.send(message)).await,
            Ok(Ok(()))
        )
    }

    /// Sends one note. `false` when the caller has gone.
    async fn tell(&mut self, text: &str) -> bool {
        self.sent += 1;
        let note = json!({
            "jsonrpc": "2.0",
            "method": "notifications/progress",
            "params": {"progressToken": self.token, "progress": self.sent, "message": text},
        });
        self.send(note).await
    }

    async fn tell_all(&mut self, notes: Vec<String>) -> bool {
        for note in notes {
            if !self.tell(&note).await {
                return false;
            }
        }
        true
    }
}

/// Makes a call for a caller that asked for progress, and says what the
/// call's run does while it is waited for. `None` when the caller went
/// away: it is then sent nothing more. A dispatch runs on a task of its
/// own and is never cut off; only the waiting for it is.
async fn with_progress(
    core: &Arc<Core>,
    route: Route,
    asker: &Asker,
    progress: &mut Progress,
) -> Option<Option<Called>> {
    if !progress.tell("The call was handed to the engine.").await {
        return None;
    }
    if let Follows::Started(wait) = route.follows {
        // The call starts a run. It is started without the wait, and the
        // run's events are followed until it rests, ends, or the caller's
        // wait is over.
        let started = {
            let (core, route, asker) = (Arc::clone(core), route.clone(), asker.clone());
            tokio::spawn(async move { core.start(&route, wait, &asker).await })
        };
        let mut following = match dispatched(started, progress).await? {
            Some(Ok(following)) => following,
            Some(Err(answer)) => return Some(Some(answer)),
            None => return Some(None),
        };
        core.following.send_modify(|count| *count += 1);
        while following.open() {
            let notes = tokio::select! {
                () = progress.messages.closed() => return None,
                notes = core.follow(&mut following, asker) => notes,
            };
            if !progress.tell_all(notes).await {
                return None;
            }
        }
        let finished = {
            let (core, asker) = (Arc::clone(core), asker.clone());
            tokio::spawn(async move { core.finish(route, following, &asker).await })
        };
        return dispatched(finished, progress).await;
    }
    // Any other call is dispatched as it was written. One that continues a
    // run the caller names is followed while it is waited for, and so is
    // each run the call starts and waits for before it answers, such as a
    // probe's discoveries, from the moment the call tells it (decision
    // 0549).
    let mut following: Vec<Following> = match route.follows {
        Follows::Continued(run) => core.resume_from(run, asker).await.into_iter().collect(),
        _ => Vec::new(),
    };
    let (runs, mut told) = RunTap::new();
    let mut known: Vec<RunId> = Vec::new();
    let mut ended: Vec<Following> = Vec::new();
    let mut work = whole(core, route, Some(runs), asker.clone());
    let outcome = loop {
        let notes = tokio::select! {
            () = progress.messages.closed() => return None,
            joined = &mut work => break joined.ok(),
            Some(run) = told.recv() => of_the_call(run, &mut known, &mut following),
            notes = followed(core, &mut following, asker) => notes,
        };
        if !progress.tell_all(notes).await {
            return None;
        }
        // A run that has ended says nothing more.
        let (over, going) = following.into_iter().partition(Following::over);
        following = going;
        ended.extend(over);
    };
    // What the call's own runs said before it answered is told before the
    // answer, read without a wait: a run the call no longer waits for is
    // not waited for here either.
    while let Ok(run) = told.try_recv() {
        if !progress
            .tell_all(of_the_call(run, &mut known, &mut following))
            .await
        {
            return None;
        }
    }
    for run in ended.iter_mut().chain(&mut following) {
        if run.named() && !progress.tell_all(core.caught_up(run, asker).await).await {
            return None;
        }
    }
    if matches!(outcome, Some(Called::Answered(_)))
        && !progress.tell("The call was answered.").await
    {
        return None;
    }
    Some(outcome)
}

/// Waits for a dispatch that runs on a task of its own, so that it is
/// never cut off. `None` when the caller went away first; `Some(None)`
/// when the task ended without an answer.
async fn dispatched<T>(work: JoinHandle<T>, progress: &Progress) -> Option<Option<T>> {
    tokio::select! {
        () = progress.messages.closed() => None,
        joined = work => Some(joined.ok()),
    }
}

/// A run the call told it waits for: followed from its first event, once,
/// however often it is told. The note that names it.
fn of_the_call(run: RunId, known: &mut Vec<RunId>, following: &mut Vec<Following>) -> Vec<String> {
    if known.contains(&run) {
        return Vec::new();
    }
    known.push(run);
    following.push(Following::of_the_call(run));
    vec![format!("The call waits for the run `{run}`.")]
}

/// The next notes of whichever followed run says something first, or a
/// wait without end when no run is followed. Every read it does not take
/// is dropped unfinished, which a follow allows.
async fn followed(core: &Core, following: &mut [Following], asker: &Asker) -> Vec<String> {
    if following.is_empty() {
        return std::future::pending().await;
    }
    let mut reads: Vec<_> = following
        .iter_mut()
        .map(|run| Box::pin(core.follow(run, asker)))
        .collect();
    std::future::poll_fn(|cx| {
        for read in &mut reads {
            if let std::task::Poll::Ready(notes) = read.as_mut().poll(cx) {
                return std::task::Poll::Ready(notes);
            }
        }
        std::task::Poll::Pending
    })
    .await
}

#[cfg(test)]
mod instruction_tests {
    use a2m_actions::{ActionRegistry, BuiltInToolset};

    /// The instructions and the schema of `a2m_action_run` say one thing:
    /// every name the sentence about its arguments gives in backticks,
    /// other than a tool's, is a field of `action.run`, and every field is
    /// named, in the instructions of each toolset.
    #[test]
    fn the_instructions_name_the_fields_the_action_run_schema_takes() {
        let registry = ActionRegistry::kernel_only();
        let def = registry.find("action.run").unwrap();
        let fields: Vec<&str> = def.input.fields.iter().map(|f| f.name.as_str()).collect();
        assert!(fields.contains(&"action"), "{fields:?}");
        assert!(fields.contains(&"input"), "{fields:?}");
        for toolset in BuiltInToolset::ALL {
            let text = a2m_actions::instructions(&registry, toolset);
            let sentence = text
                .lines()
                .flat_map(|line| line.split(". "))
                .find(|sentence| sentence.contains("whose arguments are"))
                .unwrap();
            assert!(sentence.contains("`a2m_action_run`"), "{sentence}");
            let mut named: Vec<&str> = sentence
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|name| !name.starts_with("a2m_"))
                .collect();
            named.sort_unstable();
            let mut sorted_fields = fields.clone();
            sorted_fields.sort_unstable();
            assert_eq!(named, sorted_fields, "{sentence}");
        }
        // The schema refuses what the sentence once named, `args`.
        assert!(def.input.fields.iter().all(|field| field.name != "args"));
    }
}

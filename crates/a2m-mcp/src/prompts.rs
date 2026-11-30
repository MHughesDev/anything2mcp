//! Prompts: the server's own words for a whole task, in both revisions
//! (decision 0496).
//!
//! The prompts and their text are `a2m-actions`' (its `prompts` module,
//! made from its guides); this module only serves them. `prompts/list`
//! is the same for every caller of an endpoint. `prompts/get` checks the
//! arguments first, writes each into the text as one quoted value, and
//! names every tool as this endpoint's toolset lists it. Nothing a system
//! said is ever part of a prompt (spec section 502).

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::{Map, Value as Json, json};

use crate::codes;
use crate::http::{Answer, rpc_error};
use crate::protocol::{TTL_MS, object, response, result};
use crate::tools::Core;

/// `prompts/list`: every prompt, with its arguments, on one page.
pub(crate) fn list(params: &Json, id: &Json, stateless: bool) -> Answer {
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
    let prompts: Vec<Json> = a2m_actions::prompts()
        .iter()
        .map(|prompt| {
            let arguments: Vec<Json> = prompt
                .arguments
                .iter()
                .map(|argument| {
                    json!({
                        "name": argument.name,
                        "description": argument.description,
                        "required": argument.required,
                    })
                })
                .collect();
            json!({
                "name": prompt.name,
                "title": prompt.title,
                "description": prompt.description,
                "arguments": arguments,
            })
        })
        .collect();
    let mut body = object(json!({"prompts": prompts}));
    if stateless {
        body.insert("ttlMs".to_owned(), json!(TTL_MS));
        // The same for every caller of the endpoint.
        body.insert("cacheScope".to_owned(), json!("public"));
    }
    Answer::Message(
        StatusCode::OK,
        response(id, result(stateless, body, Map::new())),
    )
}

/// The answer to a `prompts/get` whose parameters are refused.
fn invalid(id: &Json, failure: &a2m_core::Failure) -> Answer {
    rpc_error(
        StatusCode::OK,
        id,
        codes::INVALID_PARAMS,
        failure.message(),
        Some(codes::failure_data(failure)),
    )
}

/// `prompts/get`: one prompt's text, as one message from the user.
pub(crate) fn get(core: &Core, params: &Json, id: &Json, stateless: bool) -> Answer {
    let Some(name) = params.get("name").and_then(Json::as_str) else {
        return invalid(
            id,
            &codes::input(
                codes::SCHEMA_INVALID,
                "A prompt is asked for by its name, as text.",
                "Send `name`, one of the names `prompts/list` gives.",
            ),
        );
    };
    let Some(prompt) = a2m_actions::prompt(name) else {
        let known: Vec<&str> = a2m_actions::prompts()
            .iter()
            .map(|prompt| prompt.name)
            .collect();
        return invalid(
            id,
            &codes::input(
                a2m_actions::codes::NOT_FOUND,
                "No prompt has that name.",
                format!(
                    "Ask for one of the prompts `prompts/list` gives: {}.",
                    known.join(", ")
                ),
            ),
        );
    };
    let mut arguments = BTreeMap::new();
    match params.get("arguments") {
        None | Some(Json::Null) => {}
        Some(Json::Object(given)) => {
            for (key, value) in given {
                let Some(text) = value.as_str() else {
                    return invalid(
                        id,
                        &codes::input(
                            codes::SCHEMA_INVALID,
                            "A prompt's arguments are text.",
                            "Give each argument's value as text.",
                        ),
                    );
                };
                arguments.insert(key.clone(), text.to_owned());
            }
        }
        Some(_) => {
            return invalid(
                id,
                &codes::input(
                    codes::SCHEMA_INVALID,
                    "A prompt's arguments are an object.",
                    "Give `arguments` as an object of names and text values.",
                ),
            );
        }
    }
    let text = match prompt.text(core.kernel.actions(), core.builtin, &arguments) {
        Ok(text) => text,
        Err(failure) => return invalid(id, &failure),
    };
    let body = object(json!({
        "description": prompt.description,
        "messages": [{"role": "user", "content": {"type": "text", "text": text}}],
    }));
    Answer::Message(
        StatusCode::OK,
        response(id, result(stateless, body, Map::new())),
    )
}

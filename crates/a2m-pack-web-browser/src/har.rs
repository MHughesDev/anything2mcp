//! A saved traffic file in the HTTP Archive format, HAR 1.2 (decision
//! 0525): the requests another program recorded, read as a capture keeps
//! them, by structure alone.
//!
//! The file is the person's and was made outside the engine, so it is read
//! as text that may hold anything: every request's address, headers,
//! cookies, and bodies are reduced here to what [`crate::PageExchange`]
//! keeps, a method, an origin, a path by [`crate::path_by_structure`], the
//! names of a query and of headers, a status, a media type, and the names
//! and kinds of a JSON or form body and answer. No value of a query, a
//! header, a cookie, or a body is kept, and each name passes the redactor.
//! The caller passes what comes out through the contract's check,
//! `a2m_provider::kept_by_structure`, before it makes a finding of it.
//!
//! Only requests to one origin are kept: a request to another is dropped
//! and counted, as a watching tab drops one.

use std::collections::{BTreeMap, BTreeSet};

use a2m_core::Redact;
use a2m_provider::CapturedRequest;
use serde_json::Value as Json;

use crate::origin::{origin_of, path_of};
use crate::tab::{CREDENTIAL_HEADER_WORDS, body_fields, fields_of};

/// The version of the format this reader knows.
pub const HAR_VERSION: &str = "1.2";

/// The most entries of one file that are read; the rest are counted.
pub const MOST_HAR_ENTRIES: usize = 2000;

/// The request headers a browser sends by itself, which the page's script
/// did not set. A pseudo-header of HTTP/2 (`:path`) and every `sec-`
/// header are the browser's too. Data.
const BROWSERS_OWN: &[&str] = &[
    "accept",
    "accept-encoding",
    "accept-language",
    "cache-control",
    "connection",
    "content-length",
    "cookie",
    "dnt",
    "host",
    "origin",
    "pragma",
    "priority",
    "referer",
    "te",
    "upgrade-insecure-requests",
    "user-agent",
];

/// One request of the file, with the page that sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarRequest {
    /// The request, by structure.
    pub request: CapturedRequest,
    /// The path of the page that sent it, by structure: from the page the
    /// file names for the entry, when its title is an address of the
    /// origin, or else from the request's `Referer` of the origin. `None`
    /// when neither says.
    pub page: Option<String>,
}

/// What a file gave.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HarTraffic {
    /// The requests to the origin, in the file's order.
    pub requests: Vec<HarRequest>,
    /// How many entries were for another origin, and dropped.
    pub foreign: usize,
    /// How many entries were not of the format's form, and dropped.
    pub unreadable: usize,
    /// How many entries had no answer, and were dropped.
    pub unanswered: usize,
    /// How many entries were past [`MOST_HAR_ENTRIES`], and not read.
    pub past_most: usize,
}

/// Why a file was not read at all. Its words are the engine's; nothing of
/// the file is quoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarUnreadable(pub &'static str);

/// Reads a saved traffic file, keeping the requests to `origin` by
/// structure.
///
/// # Errors
///
/// [`HarUnreadable`] when the file is not JSON, has no `log` with a list of
/// `entries`, or names a version other than [`HAR_VERSION`]: a format with
/// no rule is not guessed at.
pub fn har_traffic(
    bytes: &[u8],
    origin: &str,
    redact: &dyn Redact,
) -> Result<HarTraffic, HarUnreadable> {
    let json: Json = serde_json::from_slice(bytes)
        .map_err(|_| HarUnreadable("The file is not JSON, so it is not a HAR file."))?;
    let log = json.get("log").ok_or(HarUnreadable(
        "The file has no `log`, so it is not a HAR file.",
    ))?;
    match log.get("version").and_then(Json::as_str) {
        Some(HAR_VERSION) => {}
        _ => {
            return Err(HarUnreadable(
                "The file does not say it is HAR version 1.2, the one version this reader knows.",
            ));
        }
    }
    let entries = log
        .get("entries")
        .and_then(Json::as_array)
        .ok_or(HarUnreadable("The file's `log` has no list of `entries`."))?;
    let pages: BTreeMap<&str, &str> = log
        .get("pages")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|page| {
            Some((
                page.get("id").and_then(Json::as_str)?,
                page.get("title").and_then(Json::as_str)?,
            ))
        })
        .collect();
    let mut traffic = HarTraffic::default();
    for (at, entry) in entries.iter().enumerate() {
        if at >= MOST_HAR_ENTRIES {
            traffic.past_most = entries.len() - MOST_HAR_ENTRIES;
            break;
        }
        match entry_of(entry, origin, &pages, redact) {
            Entry::Kept(request) => traffic.requests.push(*request),
            Entry::Foreign => traffic.foreign += 1,
            Entry::Unreadable => traffic.unreadable += 1,
            Entry::Unanswered => traffic.unanswered += 1,
        }
    }
    Ok(traffic)
}

enum Entry {
    Kept(Box<HarRequest>),
    Foreign,
    Unreadable,
    Unanswered,
}

/// The value of the first header of `name` in a HAR list of headers.
fn header<'a>(headers: &'a [Json], name: &str) -> Option<&'a str> {
    headers.iter().find_map(|one| {
        let own = one.get("name").and_then(Json::as_str)?;
        own.eq_ignore_ascii_case(name)
            .then(|| one.get("value").and_then(Json::as_str))
            .flatten()
    })
}

/// A media type in lowercase, without its parameters.
fn media_type(text: &str) -> String {
    text.split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// The path, by structure, of an address of `origin`.
fn page_path(address: &str, origin: &str, redact: &dyn Redact) -> Option<String> {
    (origin_of(address).as_deref() == Some(origin))
        .then(|| crate::path_by_structure(&redact.redact(path_of(address))))
}

fn entry_of(
    entry: &Json,
    origin: &str,
    pages: &BTreeMap<&str, &str>,
    redact: &dyn Redact,
) -> Entry {
    let request = entry.get("request");
    let response = entry.get("response");
    let (Some(method), Some(url), Some(status)) = (
        request
            .and_then(|request| request.get("method"))
            .and_then(Json::as_str),
        request
            .and_then(|request| request.get("url"))
            .and_then(Json::as_str),
        response
            .and_then(|response| response.get("status"))
            .and_then(Json::as_i64),
    ) else {
        return Entry::Unreadable;
    };
    let Some(own_origin) = origin_of(url) else {
        return Entry::Unreadable;
    };
    if own_origin != origin {
        return Entry::Foreign;
    }
    let Ok(status) = u16::try_from(status) else {
        return Entry::Unanswered;
    };
    if !(100..=599).contains(&status) {
        return Entry::Unanswered;
    }
    let no_headers = Vec::new();
    let headers = request
        .and_then(|request| request.get("headers"))
        .and_then(Json::as_array)
        .unwrap_or(&no_headers);
    let names: BTreeSet<String> = headers
        .iter()
        .filter_map(|one| one.get("name").and_then(Json::as_str))
        .map(str::to_ascii_lowercase)
        .filter(|name| !name.starts_with(':'))
        .collect();
    let mut credential_headers: BTreeSet<String> = names
        .iter()
        .filter(|name| {
            CREDENTIAL_HEADER_WORDS
                .iter()
                .any(|word| name.contains(word))
        })
        .cloned()
        .collect();
    let cookies = request
        .and_then(|request| request.get("cookies"))
        .and_then(Json::as_array)
        .is_some_and(|cookies| !cookies.is_empty());
    if cookies {
        credential_headers.insert("cookie".to_owned());
    }
    let set_headers: Vec<String> = names
        .iter()
        .filter(|name| {
            !credential_headers.contains(*name)
                && !name.starts_with("sec-")
                && !BROWSERS_OWN.contains(&name.as_str())
        })
        .map(|name| redact.redact(name))
        .collect();
    let address = url.split('#').next().unwrap_or(url);
    let (query, query_left_out) = crate::query_names(
        address
            .split_once('?')
            .map(|(_, query)| query)
            .unwrap_or_default(),
    );
    // The body the request sent: its text, or for a form the names of its
    // `params` when the file gives no text.
    let post = request.and_then(|request| request.get("postData"));
    let (body_media_type, body_fields, body_names_withheld) = match post {
        None => (String::new(), None, false),
        Some(post) => {
            let kind = media_type(post.get("mimeType").and_then(Json::as_str).unwrap_or(""));
            match post.get("text").and_then(Json::as_str) {
                Some(text) => {
                    let (fields, withheld) = body_fields(&kind, text.as_bytes(), redact);
                    (kind, fields, withheld)
                }
                None if kind == "application/x-www-form-urlencoded" => {
                    let names: Vec<String> = post
                        .get("params")
                        .and_then(Json::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|param| param.get("name").and_then(Json::as_str))
                        .map(|name| format!("{name}="))
                        .collect();
                    let (fields, withheld) = body_fields(&kind, names.join("&").as_bytes(), redact);
                    (kind, fields, withheld)
                }
                None => (kind, None, false),
            }
        }
    };
    let content = response.and_then(|response| response.get("content"));
    let answer_type = media_type(
        content
            .and_then(|content| content.get("mimeType"))
            .and_then(Json::as_str)
            .unwrap_or(""),
    );
    // An answer given in base64 is not decoded: it is not read as
    // structure, and says so by having no fields.
    let text = content
        .filter(|content| content.get("encoding").and_then(Json::as_str) != Some("base64"))
        .and_then(|content| content.get("text"))
        .and_then(Json::as_str);
    let json_answer = answer_type == "application/json" || answer_type.ends_with("+json");
    let (fields, names_withheld) = match text {
        Some(text) if json_answer => match serde_json::from_str::<Json>(text) {
            Ok(json) => {
                let (fields, withheld) = fields_of(&json);
                (
                    Some(
                        fields
                            .into_iter()
                            .map(|(name, kind)| (redact.redact(&name), kind))
                            .collect(),
                    ),
                    withheld,
                )
            }
            Err(_) => (None, false),
        },
        _ => (None, false),
    };
    let page = entry
        .get("pageref")
        .and_then(Json::as_str)
        .and_then(|id| pages.get(id))
        .and_then(|title| page_path(title, origin, redact))
        .or_else(|| {
            header(headers, "referer").and_then(|referer| page_path(referer, origin, redact))
        });
    Entry::Kept(Box::new(HarRequest {
        request: CapturedRequest {
            method: method.to_ascii_uppercase(),
            origin: own_origin,
            path: crate::path_by_structure(&redact.redact(path_of(address))),
            query: query.iter().map(|name| redact.redact(name)).collect(),
            query_left_out,
            credential_headers: credential_headers.into_iter().collect(),
            set_headers,
            headers_left_out: false,
            status,
            media_type: answer_type,
            fields,
            names_withheld,
            body_media_type,
            body_fields,
            body_names_withheld,
        },
        page,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "a test: a value that cannot be had stops it"
    )]

    use super::{HAR_VERSION, har_traffic};
    use a2m_core::Redact;
    use serde_json::json;

    /// A redactor that knows nothing: the reader must keep no value by its
    /// own rules, whatever the redactor knows.
    struct Knows;

    impl Redact for Knows {
        fn redact(&self, text: &str) -> String {
            text.to_owned()
        }

        fn contains_secret(&self, _text: &str) -> bool {
            false
        }
    }

    const ORIGIN: &str = "http://127.0.0.1:4010";

    #[test]
    fn a_saved_file_is_read_by_structure_and_keeps_no_value_of_its_own_origin_alone() {
        let har = json!({"log": {"version": HAR_VERSION, "creator": {"name": "example", "version": "1"},
        "pages": [{"id": "p1", "title": format!("{ORIGIN}/orders/A-100/summary")}],
        "entries": [
            {"pageref": "p1", "request": {"method": "post", "url": format!("{ORIGIN}/api/cases/rows/search?token=tok-planted-1&page=2"),
                "headers": [
                    {"name": "Cookie", "value": "session=cookie-planted-2"},
                    {"name": "Authorization", "value": "Bearer bearer-planted-3"},
                    {"name": "X-Requested-With", "value": "fetch"},
                    {"name": ":authority", "value": "127.0.0.1"}],
                "cookies": [{"name": "session", "value": "cookie-planted-2"}],
                "postData": {"mimeType": "application/json; charset=utf-8", "text": "{\"op\":\"search\",\"password\":\"password-planted-4\"}"}},
             "response": {"status": 200, "headers": [{"name": "Set-Cookie", "value": "session=cookie-planted-5"}],
                "content": {"mimeType": "application/json", "text": "{\"rows\":[{\"id\":\"row-planted-6\"}]}"}}},
            {"request": {"method": "GET", "url": "https://elsewhere.example/api/track", "headers": []},
             "response": {"status": 200, "content": {"mimeType": "application/json", "text": "{}"}}},
            {"request": {"method": "GET", "url": format!("{ORIGIN}/api/never")},
             "response": {"status": 0, "content": {}}},
            {"request": {"url": format!("{ORIGIN}/api/no-method")}, "response": {"status": 200}}
        ]}});
        let read = har_traffic(har.to_string().as_bytes(), ORIGIN, &Knows).unwrap();
        assert_eq!((read.foreign, read.unanswered, read.unreadable), (1, 1, 1));
        assert_eq!(read.requests.len(), 1);
        let one = &read.requests[0];
        assert_eq!(one.page.as_deref(), Some("/orders/A-100/summary"));
        let request = &one.request;
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/cases/rows/search");
        assert_eq!(request.query, ["page", "token"]);
        assert_eq!(request.credential_headers, ["authorization", "cookie"]);
        assert_eq!(request.set_headers, ["x-requested-with"]);
        assert_eq!(request.body_media_type, "application/json");
        let body = request.body_fields.as_ref().unwrap();
        assert_eq!(body.get("password").map(String::as_str), Some("string"));
        let answer = request.fields.as_ref().unwrap();
        assert_eq!(answer.get("[].id").map(String::as_str), None);
        assert_eq!(answer.get("rows").map(String::as_str), Some("array"));
        let kept = format!("{read:?}");
        for planted in [
            "tok-planted-1",
            "cookie-planted-2",
            "bearer-planted-3",
            "password-planted-4",
            "cookie-planted-5",
            "row-planted-6",
            "elsewhere",
        ] {
            assert!(!kept.contains(planted), "{planted}: {kept}");
        }
    }

    #[test]
    fn a_file_that_is_not_har_one_point_two_is_not_read() {
        for text in [
            "not json".to_owned(),
            json!({"entries": []}).to_string(),
            json!({"log": {"version": "1.1", "entries": []}}).to_string(),
            json!({"log": {"version": HAR_VERSION}}).to_string(),
        ] {
            assert!(
                har_traffic(text.as_bytes(), ORIGIN, &Knows).is_err(),
                "{text}"
            );
        }
    }
}

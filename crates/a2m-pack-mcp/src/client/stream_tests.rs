//! The HTTP link against a loopback server that answers each request with
//! the bytes a test gives, on a connection of its own: the rules for a
//! session and for the limits of an event stream, which the test stand does
//! not break (decision 0533; after pull request 58).

#![allow(clippy::unwrap_used, reason = "a test stops at a failed exchange")]

use std::time::Duration;

use a2m_provider::Sent;
use tokio::net::TcpListener;

use super::*;

const STREAM: &str = "Text/Event-Stream; charset=utf-8";

fn limits() -> Limits {
    Limits {
        max_message_bytes: 1024,
        max_stream_bytes: 4096,
        max_tools: 10,
        max_tool_pages: 1,
        list_max_age: Duration::ZERO,
    }
}

fn deadline() -> Deadline {
    Deadline::after(Duration::from_secs(10))
}

/// A link to a server that sends each of `replies`, a content type and a
/// body, with a session identifier, to one request each, and closes the
/// connection after it.
async fn server(replies: Vec<(&'static str, String)>) -> (HttpLink, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let link = HttpLink::new(
        &format!("http://{}/mcp", listener.local_addr().unwrap()),
        vec![],
        false,
        limits(),
    )
    .unwrap();
    let task = tokio::spawn(async move {
        for (kind, body) in replies {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = BufReader::new(socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(socket.read_line(&mut headers).await.unwrap(), 0);
            }
            let length: usize = headers
                .to_ascii_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            socket.read_exact(&mut vec![0; length]).await.unwrap();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nMcp-Session-Id: example\r\nConnection: close\r\n\r\n{body}"
            );
            // The client may have stopped reading at a limit.
            let _ = socket.write_all(response.as_bytes()).await;
        }
    });
    (link, task)
}

async fn request(link: &HttpLink) -> Result<Json, StepFailure> {
    link.request(
        1,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        Revision::Handshake,
        None,
        deadline(),
    )
    .await
}

#[tokio::test]
async fn only_a_successful_answer_to_the_request_starts_a_session() {
    for (kind, body) in [
        // Another request's answer, a stream cut before its event ended,
        // and data that is not JSON: the request's fate is unknown.
        (
            STREAM,
            "data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}\n\n",
        ),
        (
            STREAM,
            "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n",
        ),
        (STREAM, "data: invalid\n\n"),
        // The server's own error, as JSON and on a stream: answered, and
        // still no session.
        (
            "application/json",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32603,\"message\":\"no\"}}",
        ),
        (
            STREAM,
            "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32603,\"message\":\"no\"}}\n\n",
        ),
    ] {
        let (link, task) = server(vec![(kind, body.to_owned())]).await;
        let _ = request(&link).await;
        assert!(link.session().is_none(), "{body}");
        task.await.unwrap();
    }
    let (link, task) = server(vec![(
        STREAM,
        "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"tools\":[]}}\n\n".to_owned(),
    )])
    .await;
    request(&link).await.unwrap();
    assert_eq!(link.session().as_deref(), Some("example"));
    task.await.unwrap();
}

#[tokio::test]
async fn one_message_is_held_to_its_limit_before_it_ends_and_the_stream_to_its_own() {
    // One data line longer than a message may be, that never ends: stopped
    // at the limit of one message, well within the stream's.
    let open = format!("data: {}", "x".repeat(2_000));
    // Comments and empty events, each short: stopped at the stream's limit.
    let chatter = ":\n\n".repeat(2_000);
    for (body, limit) in [
        (open, "`max_message_bytes`"),
        (chatter, "`max_stream_bytes`"),
    ] {
        let (link, task) = server(vec![(STREAM, body)]).await;
        let failure = request(&link).await.unwrap_err();
        assert_eq!(failure.sent, Sent::Unknown);
        assert!(
            failure.failure.message().contains(limit),
            "{}",
            failure.failure.message()
        );
        task.await.unwrap();
    }
}

#[tokio::test]
async fn a_list_with_more_pages_than_the_limit_is_answered_and_names_it() {
    let (link, task) = server(vec![(
        STREAM,
        "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"tools\":[],\"nextCursor\":\"private\"}}\n\n"
            .to_owned(),
    )])
    .await;
    let client = Client::connect(
        Link::Http(link),
        Revision::NoHandshake,
        limits(),
        deadline(),
    )
    .await
    .unwrap();
    let failure = client.list_tools(deadline()).await.unwrap_err();
    assert_eq!(failure.sent, Sent::Answered);
    assert!(failure.failure.message().contains("`max_tool_pages`"));
    assert!(!failure.failure.message().contains("private"));
    task.await.unwrap();
}

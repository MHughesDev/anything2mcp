//! A loopback stand that can keep the reply open or end it part way through.
#![allow(clippy::unwrap_used, reason = "a test stops at a failed exchange")]

use super::*;
use a2m_provider::Sent;
use std::time::Duration;
use tokio::net::TcpListener;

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

const TYPE: &str = "Text/Event-Stream; charset=utf-8";

/// Each response gets its own connection. For a final open stream the stand
/// waits for the client to disconnect before returning.
async fn stand(
    replies: Vec<(&'static str, &'static str)>,
    open: bool,
) -> (HttpLink, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let link = HttpLink::new(
        &format!("http://{}/mcp", listener.local_addr().unwrap()),
        vec![],
        false,
        limits(),
    )
    .unwrap();
    let task = tokio::spawn(async move {
        let last = replies.len() - 1;
        for (index, (kind, body)) in replies.into_iter().enumerate() {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = BufReader::new(socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(socket.read_line(&mut headers).await.unwrap(), 0);
            }
            let lower = headers.to_ascii_lowercase();
            assert_eq!(lower.contains("mcp-session-id: example"), index > 0);
            let length: usize = lower
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            socket.read_exact(&mut vec![0; length]).await.unwrap();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nMcp-Session-Id: example\r\nConnection: close\r\n\r\n{body}"
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            if index == last && open {
                let _ = socket.read_u8().await;
            }
        }
    });
    (link, task)
}

#[tokio::test]
async fn a_handshake_and_a_call_can_change_framing_without_losing_the_session() {
    let (link,server) = stand(vec![
        (TYPE,"event: message\r\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2025-11-25\"}}\r\n\r\n"),
        ("application/json",""),
        ("application/json",r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#),
        (TYPE,": ping\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/tools/list_changed\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{\"content\":[],\"structuredContent\":{\"ready\":true}}}\n\n"),
    ],true).await;
    let client = Client::connect(Link::Http(link), Revision::Handshake, limits(), deadline())
        .await
        .unwrap();
    assert!(client.list_tools(deadline()).await.unwrap().is_empty());
    let answer = client
        .call_tool("example", json!({}), deadline())
        .await
        .unwrap();
    assert_eq!(answer.structured, Some(json!({"ready":true})));
    assert!(client.take_list_changed());
    assert!(!client.take_list_changed());
    assert!(!client.gives_notice());
    server.await.unwrap();
}

#[tokio::test]
async fn an_uncertain_response_never_installs_a_session_or_replays_the_call() {
    for body in [
        "data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}\n\n",
        "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n",
        "data: invalid\n\n",
    ] {
        let (link, server) = stand(vec![(TYPE, body)], false).await;
        let failure = link
            .request(1, &json!({"id":1}), Revision::Handshake, None, deadline())
            .await
            .unwrap_err();
        assert_eq!(failure.sent, Sent::Unknown);
        assert!(link.session().is_none());
        server.await.unwrap();
    }
}

#[tokio::test]
async fn a_streamed_protocol_error_is_answered_and_a_page_limit_stops_the_listing() {
    for (body, reason) in [
        (
            "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32603,\"message\":\"private\"}}\n\n",
            "-32603",
        ),
        (
            "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"tools\":[],\"nextCursor\":\"private\"}}\n\n",
            "max_tool_pages",
        ),
    ] {
        let (link, server) = stand(vec![(TYPE, body)], false).await;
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
        assert!(failure.to_string().contains(reason));
        assert!(!failure.to_string().contains("private"));
        server.await.unwrap();
    }
}

#[test]
fn arbitrary_chunk_boundaries_bom_priming_and_multiline_data() {
    let wire = "\u{feff}id: 1\rdata:\r\r: ping\r\nevent: message\r\ndata: {\"jsonrpc\":\"2.0\",\r\ndata:\"id\":1,\"result\":\"✓\"}\r\n\r\n";
    for split in 0..=wire.len() {
        let mut reader = Events::new(128, wire.len());
        let (a, b) = wire.as_bytes().split_at(split);
        let result = reader
            .feed(a, |_| {})
            .unwrap()
            .or_else(|| reader.feed(b, |_| {}).unwrap());
        assert_eq!(result.unwrap()["result"], "✓");
    }
}

#[test]
fn neither_fragmentation_nor_heartbeats_bypass_limits() {
    let mut events = Events::new(8, 1024);
    events.feed(b"data: 1234\n", |_| {}).unwrap();
    assert_eq!(
        events.feed(b"data: 5678\n", |_| {}),
        Err(Invalid::MessageLimit)
    );
    let mut events = Events::new(1024, 6);
    events.feed(b":\n\n:\n\n", |_| {}).unwrap();
    assert_eq!(events.feed(b":", |_| {}), Err(Invalid::StreamLimit));
}

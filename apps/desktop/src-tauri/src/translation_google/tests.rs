use super::*;
#[cfg(windows)]
#[path = "tests/system_proxy.rs"]
mod system_proxy;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

struct Request {
    headers: String,
    form: BTreeMap<String, String>,
}

struct Reply {
    status: &'static str,
    body: String,
    headers: &'static str,
    release: Option<std::sync::mpsc::Receiver<()>>,
}

impl Reply {
    fn translation(text: &str, detected: &str) -> Self {
        Self {
            status: "200 OK",
            body: serde_json::json!([
                [[text, "original", null, null]],
                [["dictionary"]],
                detected,
                ["transliteration"]
            ])
            .to_string(),
            headers: "Content-Type: application/json\r\n",
            release: None,
        }
    }
}

struct Server {
    endpoint: String,
    worker: tokio::task::JoinHandle<Vec<Request>>,
    observed: tokio::sync::mpsc::UnboundedReceiver<()>,
}

impl Server {
    fn new(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!(
            "http://{}/translate_a/single",
            listener.local_addr().unwrap()
        );
        let (observed, observations) = tokio::sync::mpsc::unbounded_channel();
        let worker = tokio::task::spawn_blocking(move || {
            let mut requests = Vec::new();
            for reply in replies {
                let deadline = Instant::now() + Duration::from_secs(3);
                let mut socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            if Instant::now() >= deadline {
                                return requests;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("Loopback accept: {error}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let count = socket.read(&mut buffer).unwrap();
                    assert!(count > 0, "Incomplete loopback request");
                    bytes.extend_from_slice(&buffer[..count]);
                    let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") else {
                        continue;
                    };
                    let headers = String::from_utf8(bytes[..end].to_vec()).unwrap();
                    let length: usize = headers
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(|value| value.parse().unwrap())
                        })
                        .unwrap();
                    if bytes.len() < end + 4 + length {
                        continue;
                    }
                    let form = form_urlencoded::parse(&bytes[end + 4..end + 4 + length])
                        .into_owned()
                        .collect();
                    requests.push(Request { headers, form });
                    let _ = observed.send(());
                    break;
                }
                if let Some(release) = reply.release {
                    release.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                let _ = write!(
                    socket,
                    "HTTP/1.1 {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.status,
                    reply.headers,
                    reply.body.len(),
                    reply.body
                );
            }
            requests
        });
        Self {
            endpoint,
            worker,
            observed: observations,
        }
    }
}

#[tokio::test]
async fn google_posts_form_and_returns_plain_translation_without_credentials() {
    let server = Server::new(vec![Reply::translation("你好\n世界", "fr")]);
    let result = translate_at(
        &server.endpoint,
        "Bonjour\nmonde",
        "auto",
        "zh-CN",
        |_, _, _| {},
    )
    .await;
    let requests = server.worker.await.unwrap();
    let result = result.unwrap();
    assert_eq!(
        (
            result.text.as_str(),
            result.source.as_str(),
            result.target.as_str()
        ),
        ("你好\n世界", "fr", "zh-CN")
    );
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .headers
            .starts_with("POST /translate_a/single HTTP/1.1")
    );
    assert!(
        requests[0]
            .headers
            .to_ascii_lowercase()
            .contains("content-type: application/x-www-form-urlencoded")
    );
    assert!(
        !requests[0]
            .headers
            .to_ascii_lowercase()
            .contains("authorization:")
    );
    assert_eq!(
        requests[0].form,
        BTreeMap::from([
            ("client".into(), "gtx".into()),
            ("dt".into(), "t".into()),
            ("sl".into(), "auto".into()),
            ("tl".into(), "zh-CN".into()),
            ("q".into(), "Bonjour\nmonde".into()),
        ])
    );
}

#[tokio::test]
async fn google_chunks_five_thousand_unicode_characters_and_locks_french_fallback_before_progress()
{
    let server = Server::new(vec![
        Reply::translation("wrong target", "zh-CN"),
        Reply::translation("Premier", "zh-CN"),
        Reply::translation("Suite", "en"),
    ]);
    let text = format!("{}\n\n{}", "学".repeat(3990), "文".repeat(1008));
    let mut deltas = Vec::new();
    let result = translate_at(
        &server.endpoint,
        &text,
        "auto",
        "zh-CN",
        |text, source, target| {
            deltas.push((text.to_string(), source.to_string(), target.to_string()));
        },
    )
    .await;
    let requests = server.worker.await.unwrap();
    let result = result.unwrap();
    assert_eq!(
        (
            result.text.as_str(),
            result.source.as_str(),
            result.target.as_str()
        ),
        ("Premier\n\nSuite", "zh-CN", "fr")
    );
    assert_eq!(
        deltas,
        vec![
            ("Premier\n\n".into(), "zh-CN".into(), "fr".into()),
            ("Suite".into(), "zh-CN".into(), "fr".into())
        ]
    );
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].form["q"], "学".repeat(3990));
    assert_eq!(requests[0].form["sl"], "auto");
    assert_eq!(requests[0].form["tl"], "zh-CN");
    assert_eq!(requests[1].form["sl"], "zh-CN");
    assert_eq!(requests[1].form["tl"], "fr");
    assert_eq!(requests[2].form["q"], "文".repeat(1008));
    assert_eq!(requests[2].form["sl"], "zh-CN");
    assert_eq!(requests[2].form["tl"], "fr");
}

#[tokio::test]
async fn google_reports_blocks_limits_changed_payloads_and_rejected_redirects() {
    for (status, body, expected) in [
        (
            "401 Unauthorized",
            "".into(),
            "service_blocked_or_unavailable",
        ),
        ("403 Forbidden", "".into(), "service_blocked_or_unavailable"),
        ("429 Too Many Requests", "".into(), "quota_or_rate_limited"),
        (
            "200 OK",
            "<html>CAPTCHA required</html>".into(),
            "service_blocked_or_unavailable",
        ),
        (
            "200 OK",
            r#"{"error":{"message":"CAPTCHA required"}}"#.into(),
            "service_blocked_or_unavailable",
        ),
        ("200 OK", "{changed".into(), "invalid_response"),
        ("200 OK", "[]".into(), "invalid_response"),
        ("200 OK", "x".repeat(256 * 1024 + 1), "invalid_response"),
        (
            "200 OK",
            r#"[[["hello","original"]],null,"x"]"#.into(),
            "invalid_response",
        ),
        (
            "200 OK",
            r#"[[["","original"]],null,"fr"]"#.into(),
            "invalid_response",
        ),
        ("302 Found", "".into(), "invalid_response"),
        ("500 Server Error", "".into(), "invalid_response"),
        (
            "503 Service Unavailable",
            "<html>unusual traffic CAPTCHA</html>".into(),
            "service_blocked_or_unavailable",
        ),
    ] {
        let server = Server::new(vec![Reply {
            status,
            body,
            headers: "Location: http://127.0.0.1:9/escape\r\n",
            release: None,
        }]);
        let mut deltas = Vec::new();
        let result = translate_at(&server.endpoint, "Bonjour", "auto", "en", |text, _, _| {
            deltas.push(text.to_string())
        })
        .await;
        let requests = server.worker.await.unwrap();
        assert_eq!(result.unwrap_err(), expected, "{status}");
        assert!(deltas.is_empty());
        assert_eq!(requests.len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn google_request_times_out_at_thirty_seconds() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new(vec![reply]);
    let endpoint = server.endpoint.clone();
    let operation =
        tokio::spawn(
            async move { translate_at(&endpoint, "Bonjour", "fr", "en", |_, _, _| {}).await },
        );
    server.observed.recv().await.unwrap();
    tokio::time::advance(Duration::from_millis(29_999)).await;
    tokio::task::yield_now().await;
    assert!(!operation.is_finished());
    tokio::time::advance(Duration::from_millis(1)).await;
    assert_eq!(operation.await.unwrap().unwrap_err(), "network_or_timeout");
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn shared_keyless_deadline_stops_chunks_at_ninety_seconds() {
    let mut releases = Vec::new();
    let replies = (0..4)
        .map(|_| {
            let (release, hold) = std::sync::mpsc::channel();
            releases.push(release);
            let mut reply = Reply::translation("part", "zh-CN");
            reply.release = Some(hold);
            reply
        })
        .collect();
    let mut server = Server::new(replies);
    let endpoint = server.endpoint.clone();
    let (emit, mut deltas) = tokio::sync::mpsc::unbounded_channel();
    let operation = tokio::spawn(async move {
        let text = format!("学\n\n{}", "文".repeat(4997));
        translate_at(&endpoint, &text, "auto", "zh-CN", |text, _, _| {
            emit.send(text.to_string()).unwrap();
        })
        .await
    });
    for (index, release) in releases.iter().take(3).enumerate() {
        server.observed.recv().await.unwrap();
        tokio::time::advance(Duration::from_secs(29)).await;
        release.send(()).unwrap();
        if index == 1 {
            assert_eq!(deltas.recv().await.unwrap(), "part\n\n");
        }
        if index == 2 {
            assert_eq!(deltas.recv().await.unwrap(), "part");
        }
    }
    server.observed.recv().await.unwrap();
    assert!(!operation.is_finished());
    tokio::time::advance(Duration::from_secs(3)).await;
    assert_eq!(operation.await.unwrap().unwrap_err(), "network_or_timeout");
    releases[3].send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 4);
    assert!(deltas.try_recv().is_err());
}

#[tokio::test]
async fn google_cancellation_drops_pending_chunk_without_late_progress() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new(vec![Reply::translation("first", "fr"), reply]);
    let endpoint = server.endpoint.clone();
    let (emit, mut deltas) = tokio::sync::mpsc::unbounded_channel();
    let operation = tokio::spawn(async move {
        translate_at(&endpoint, &"é".repeat(5000), "fr", "en", |text, _, _| {
            emit.send(text.to_string()).unwrap();
        })
        .await
    });
    server.observed.recv().await.unwrap();
    assert_eq!(deltas.recv().await.unwrap(), "first");
    server.observed.recv().await.unwrap();
    operation.abort();
    assert!(operation.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 2);
    assert!(deltas.try_recv().is_err());
}

#[tokio::test]
async fn google_preserves_partial_output_and_locks_unsupported_detection() {
    for failed in [false, true] {
        let second = if failed {
            Reply {
                status: "429 Too Many Requests",
                body: String::new(),
                headers: "",
                release: None,
            }
        } else {
            Reply::translation("second", "fr")
        };
        let server = Server::new(vec![Reply::translation("first", "es"), second]);
        let text = format!("{}\n\n{}", "é".repeat(3990), "é".repeat(1008));
        let mut deltas = Vec::new();
        let result = translate_at(
            &server.endpoint,
            &text,
            "auto",
            "en",
            |text, source, target| {
                deltas.push((text.to_string(), source.to_string(), target.to_string()));
            },
        )
        .await;
        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1].form["sl"], "es");
        assert_eq!(requests[1].form["tl"], "en");
        assert_eq!(deltas[0], ("first\n\n".into(), "auto".into(), "en".into()));
        if failed {
            assert_eq!(result.unwrap_err(), "quota_or_rate_limited");
            assert_eq!(deltas.len(), 1);
        } else {
            let result = result.unwrap();
            assert_eq!(
                (
                    result.text.as_str(),
                    result.source.as_str(),
                    result.target.as_str()
                ),
                ("first\n\nsecond", "auto", "en")
            );
        }
    }
}

#[tokio::test]
async fn google_splits_at_sentences_or_unicode_boundaries_and_preserves_explicit_source() {
    for (text, first, second, output) in [
        (
            format!("{}. {}", "a".repeat(3990), "b".repeat(1000)),
            format!("{}.", "a".repeat(3990)),
            "b".repeat(1000),
            "one two",
        ),
        (
            "🗼".repeat(5000),
            "🗼".repeat(4000),
            "🗼".repeat(1000),
            "onetwo",
        ),
    ] {
        let server = Server::new(vec![
            Reply::translation("one", "zh-CN"),
            Reply::translation("two", "en"),
        ]);
        let result = translate_at(&server.endpoint, &text, "fr", "zh-CN", |_, _, _| {})
            .await
            .unwrap();
        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].form["q"], first);
        assert_eq!(requests[1].form["q"], second);
        assert_eq!(requests[1].form["sl"], "fr");
        assert_eq!(
            (
                result.text.as_str(),
                result.source.as_str(),
                result.target.as_str()
            ),
            (output, "fr", "zh-CN")
        );
    }
    for text in [String::new(), "é".repeat(5001), "hello\0world".into()] {
        assert_eq!(
            translate_at("http://127.0.0.1:9", &text, "auto", "fr", |_, _, _| {})
                .await
                .unwrap_err(),
            "invalid_request"
        );
    }
}

#[cfg(windows)]
#[test]
#[ignore = "WebView2 host for native-translation-google-check.mjs"]
fn native_translation_host() {
    let endpoint = std::env::var("LEXIQUE_TEST_GOOGLE_ENDPOINT").unwrap();
    let url = reqwest::Url::parse(&endpoint).unwrap();
    assert_eq!(url.scheme(), "http");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert!(url.username().is_empty() && url.password().is_none());
    TEST_ENDPOINT.set(endpoint).unwrap();
    if let Ok(endpoint) = std::env::var("LEXIQUE_TEST_MICROSOFT_ENDPOINT") {
        let url = reqwest::Url::parse(&endpoint).unwrap();
        assert_eq!(url.scheme(), "http");
        assert_eq!(url.host_str(), Some("127.0.0.1"));
        assert!(url.username().is_empty() && url.password().is_none());
        crate::translation_microsoft::TEST_ENDPOINT
            .set(endpoint)
            .unwrap();
    }
    crate::run();
}

#[tokio::test]
#[ignore = "Live Google system-proxy connectivity smoke"]
async fn live_google_system_proxy_smoke() {
    let started = Instant::now();
    let result = translate("Bonjour", "fr", "zh-CN", |_, _, _| {}).await;
    println!(
        "{}",
        serde_json::json!({ "host": HOST, "elapsed_ms": started.elapsed().as_millis(), "result": result.as_ref().ok(), "error": result.as_ref().err() })
    );
    assert!(result.is_ok(), "Live Google smoke: {:?}", result.err());
}

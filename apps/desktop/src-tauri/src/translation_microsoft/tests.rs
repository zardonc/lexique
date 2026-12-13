use super::*;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[tokio::test]
#[ignore = "Live Microsoft system-proxy connectivity smoke"]
async fn live_microsoft_system_proxy_smoke() {
    let started = Instant::now();
    let result = translate("Bonjour", "fr", "zh-CN", |_, _, _| {}).await;
    println!(
        "{}",
        serde_json::json!({ "host": HOST, "elapsed_ms": started.elapsed().as_millis(), "result": result.as_ref().ok(), "error": result.as_ref().err() })
    );
    assert!(result.is_ok(), "Live Microsoft smoke: {:?}", result.err());
}

struct Request {
    headers: String,
    form: BTreeMap<String, String>,
}

struct Reply {
    status: &'static str,
    body: String,
    headers: String,
    release: Option<std::sync::mpsc::Receiver<()>>,
}

impl Reply {
    fn redirect(location: &str) -> Self {
        Self {
            status: "302 Found",
            body: String::new(),
            headers: format!("Location: {location}\r\n"),
            release: None,
        }
    }
    fn page() -> Self {
        let key = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        Self {
            status: "200 OK",
            body: format!(
                r#"<html><script>IG:"issued-ig"; params_AbusePreventionHelper = [{key},"anonymous-token",3600000];</script><div data-iid="translator.1"></div></html>"#
            ),
            headers: "Set-Cookie: session=anonymous-cookie; Secure; HttpOnly; Path=/\r\n".into(),
            release: None,
        }
    }

    fn translation(text: &str, detected: &str) -> Self {
        Self {
            status: "200 OK",
            body: serde_json::json!([{
                "detectedLanguage": {"language": detected, "score": 1},
                "translations": [{"text": text, "to": "zh-Hans", "transliteration": "ignored"}]
            }])
            .to_string(),
            headers: "Content-Type: application/json\r\n".into(),
            release: None,
        }
    }

    fn failure(status: &'static str, body: &str) -> Self {
        Self {
            status,
            body: body.into(),
            headers: String::new(),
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
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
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
                        .unwrap_or(0);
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

    fn microsoft(&self) -> Microsoft {
        let mut microsoft = Microsoft::new().unwrap();
        microsoft.endpoint = Some(self.endpoint.clone());
        microsoft
    }
}

#[tokio::test]
async fn microsoft_gets_anonymous_session_then_posts_plain_translation_without_credentials() {
    let server = Server::new(vec![Reply::page(), Reply::translation("你好\n世界", "fr")]);
    let result = server
        .microsoft()
        .translate("Bonjour\nmonde", "auto", "zh-CN", |_, _, _| {})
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
    assert_eq!(requests.len(), 2);
    assert!(requests[0].headers.starts_with("GET /translator HTTP/1.1"));
    assert!(requests[1].headers.starts_with("POST /ttranslatev3?"));
    assert!(
        requests[1]
            .headers
            .contains("IG=issued-ig&IID=translator.1")
    );
    let headers = requests[1].headers.to_ascii_lowercase();
    assert!(headers.contains("host: www.bing.com"));
    assert!(headers.contains("cookie: session=anonymous-cookie"));
    assert!(!headers.contains("authorization:"));
    assert!(headers.contains("content-type: application/x-www-form-urlencoded"));
    let form = &requests[1].form;
    assert_eq!(form["fromLang"], "auto-detect");
    assert_eq!(form["to"], "zh-Hans");
    assert_eq!(form["text"], "Bonjour\nmonde");
    assert_eq!(form["token"], "anonymous-token");
    assert!(form["key"].parse::<u64>().is_ok());
}

#[tokio::test]
async fn microsoft_follows_allowlisted_redirect_and_posts_to_the_session_issuer() {
    let server = Server::new(vec![
        Reply::redirect("https://cn.bing.com/translator"),
        Reply::page(),
        Reply::translation("你好", "fr"),
    ]);
    let result = server
        .microsoft()
        .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
        .await;
    let requests = server.worker.await.unwrap();
    assert_eq!(result.unwrap().text, "你好");
    assert_eq!(requests.len(), 3);
    assert!(requests[0].headers.contains("host: www.bing.com"));
    assert!(requests[1].headers.contains("host: cn.bing.com"));
    assert!(requests[2].headers.contains("host: cn.bing.com"));
    assert!(
        requests[2]
            .headers
            .contains("cookie: session=anonymous-cookie")
    );
}

#[tokio::test]
async fn microsoft_reuses_session_and_updated_cookies_across_translations() {
    let mut first = Reply::translation("你好", "fr");
    first
        .headers
        .push_str("Set-Cookie: session=updated-cookie; Path=/\r\n");
    let server = Server::new(vec![Reply::page(), first, Reply::translation("世界", "fr")]);
    let microsoft = server.microsoft();
    let first = microsoft
        .translate("Bonjour", "fr", "zh-CN", |_, _, _| {})
        .await;
    let second = microsoft
        .translate("monde", "fr", "zh-CN", |_, _, _| {})
        .await;
    let requests = server.worker.await.unwrap();
    assert_eq!(first.unwrap().text, "你好");
    assert_eq!(second.unwrap().text, "世界");
    assert_eq!(requests.len(), 3);
    assert!(requests[1].headers.starts_with("POST "));
    assert!(requests[2].headers.starts_with("POST "));
    assert!(
        requests[2]
            .headers
            .contains("cookie: session=updated-cookie")
    );
}

#[tokio::test]
async fn microsoft_refreshes_a_rejected_session_once_before_succeeding() {
    let mut refreshed = Reply::page();
    refreshed.body = refreshed.body.replace("anonymous-token", "refreshed-token");
    let server = Server::new(vec![
        Reply::page(),
        Reply::failure("403 Forbidden", ""),
        refreshed,
        Reply::translation("你好", "fr"),
    ]);
    let result = server
        .microsoft()
        .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
        .await;
    let requests = server.worker.await.unwrap();
    assert_eq!(result.unwrap().text, "你好");
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[1].form["token"], "anonymous-token");
    assert_eq!(requests[3].form["token"], "refreshed-token");
}

#[tokio::test]
async fn microsoft_refreshes_an_expired_session_before_sending_text() {
    let mut expired = Reply::page();
    expired.body = r#"<html><script>IG:"expired-ig"; params_AbusePreventionHelper=[1,"expired-token",60000];</script><div data-iid="translator.1"></div></html>"#.into();
    let server = Server::new(vec![
        expired,
        Reply::page(),
        Reply::translation("你好", "fr"),
    ]);
    let result = server
        .microsoft()
        .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
        .await;
    let requests = server.worker.await.unwrap();
    assert_eq!(result.unwrap().text, "你好");
    assert_eq!(requests.len(), 3);
    assert!(requests[0].headers.starts_with("GET "));
    assert!(requests[1].headers.starts_with("GET "));
    assert_eq!(requests[2].form["token"], "anonymous-token");
}

#[tokio::test]
async fn microsoft_stops_on_json_captcha_without_refresh_or_progress() {
    for phase in ["get", "post"] {
        for status in ["200 OK", "403 Forbidden"] {
            let blocked = Reply::failure(status, r#"{"ShowCaptcha":true,"StatusCode":403}"#);
            let replies = if phase == "get" {
                vec![blocked]
            } else {
                vec![Reply::page(), blocked]
            };
            let server = Server::new(replies);
            let mut deltas = Vec::new();
            let result = server
                .microsoft()
                .translate("Bonjour", "auto", "zh-CN", |text, _, _| {
                    deltas.push(text.to_string())
                })
                .await;
            let requests = server.worker.await.unwrap();
            assert_eq!(
                result.unwrap_err(),
                "service_blocked_or_unavailable",
                "{phase} {status}"
            );
            assert_eq!(requests.len(), if phase == "get" { 1 } else { 2 });
            assert!(deltas.is_empty());
        }
    }
}

#[tokio::test]
async fn microsoft_rejects_malformed_detected_languages_before_progress() {
    for detected in ["x", "", "fr unexpected"] {
        let server = Server::new(vec![Reply::page(), Reply::translation("hello", detected)]);
        let mut deltas = Vec::new();
        let result = server
            .microsoft()
            .translate("Bonjour", "auto", "en", |text, _, _| {
                deltas.push(text.to_string())
            })
            .await;
        assert_eq!(result.unwrap_err(), "invalid_response");
        assert!(deltas.is_empty());
        assert_eq!(server.worker.await.unwrap().len(), 2);
    }
}

#[tokio::test]
async fn microsoft_limits_redirects_to_three_and_rejects_other_hosts_or_http() {
    for location in [
        "https://other.example/translator",
        "http://cn.bing.com/translator",
        "https://www.bing.com.other.example/translator",
        "https://cn.bing.com:444/translator",
        "https://user:password@www.bing.com/translator",
    ] {
        let server = Server::new(vec![Reply::redirect(location)]);
        let result = server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await;
        assert_eq!(result.unwrap_err(), "invalid_response");
        assert_eq!(server.worker.await.unwrap().len(), 1);
    }
    for hops in [3, 4] {
        let mut replies: Vec<_> = (0..hops)
            .map(|index| {
                Reply::redirect(if index % 2 == 0 {
                    "https://cn.bing.com/translator"
                } else {
                    "https://www.bing.com/translator"
                })
            })
            .collect();
        if hops == 3 {
            replies.extend([Reply::page(), Reply::translation("你好", "fr")]);
        }
        let server = Server::new(replies);
        let result = server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await;
        let requests = server.worker.await.unwrap();
        if hops == 3 {
            assert_eq!(result.unwrap().text, "你好");
            assert_eq!(requests.len(), 5);
            assert!(requests[4].headers.contains("host: cn.bing.com"));
        } else {
            assert_eq!(result.unwrap_err(), "invalid_response");
            assert_eq!(requests.len(), 4);
        }
    }
}

#[tokio::test]
async fn microsoft_scopes_cookies_to_the_issuing_host_and_path() {
    let mut redirect = Reply::redirect("https://cn.bing.com/translator");
    redirect.headers.push_str("Set-Cookie: www-only=private; Path=/; Secure\r\nSet-Cookie: shared=anonymous; Domain=.bing.com; Path=/; Secure\r\nSet-Cookie: page-only=page; Domain=.bing.com; Path=/translator; Secure\r\n");
    let server = Server::new(vec![
        redirect,
        Reply::page(),
        Reply::translation("你好", "fr"),
    ]);
    assert_eq!(
        server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await
            .unwrap()
            .text,
        "你好"
    );
    let requests = server.worker.await.unwrap();
    assert!(requests[1].headers.contains("shared=anonymous"));
    assert!(requests[1].headers.contains("page-only=page"));
    assert!(!requests[1].headers.contains("www-only=private"));
    assert!(requests[2].headers.contains("session=anonymous-cookie"));
    assert!(requests[2].headers.contains("shared=anonymous"));
    assert!(!requests[2].headers.contains("page-only=page"));
    assert!(!requests[2].headers.contains("www-only=private"));
}

#[tokio::test]
async fn microsoft_never_follows_post_redirects() {
    let server = Server::new(vec![
        Reply::page(),
        Reply::redirect("https://cn.bing.com/ttranslatev3"),
    ]);
    assert_eq!(
        server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await
            .unwrap_err(),
        "invalid_response"
    );
    assert_eq!(server.worker.await.unwrap().len(), 2);
}

#[tokio::test]
async fn microsoft_refreshes_http_and_response_rejections_only_once() {
    for rejected in [
        ("401 Unauthorized", ""),
        ("403 Forbidden", ""),
        ("200 OK", r#"{"StatusCode":401}"#),
        ("200 OK", r#"[{"StatusCode":403}]"#),
    ] {
        let server = Server::new(vec![
            Reply::page(),
            Reply::failure(rejected.0, rejected.1),
            Reply::page(),
            Reply::failure(rejected.0, rejected.1),
        ]);
        assert_eq!(
            server
                .microsoft()
                .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
                .await
                .unwrap_err(),
            "service_blocked_or_unavailable"
        );
        assert_eq!(server.worker.await.unwrap().len(), 4);
    }
}

#[tokio::test]
async fn microsoft_shares_one_refresh_budget_across_chunks_and_preserves_progress() {
    let server = Server::new(vec![
        Reply::page(),
        Reply::failure("401 Unauthorized", ""),
        Reply::page(),
        Reply::translation("first", "fr"),
        Reply::failure("403 Forbidden", ""),
    ]);
    let mut deltas = Vec::new();
    let result = server
        .microsoft()
        .translate(&"é".repeat(1001), "fr", "en", |text, _, _| {
            deltas.push(text.to_string())
        })
        .await;
    assert_eq!(result.unwrap_err(), "service_blocked_or_unavailable");
    assert_eq!(deltas, ["first"]);
    assert_eq!(server.worker.await.unwrap().len(), 5);
}

#[tokio::test]
async fn microsoft_chunks_five_thousand_characters_and_locks_french_fallback_before_deltas() {
    let mut replies = vec![
        Reply::page(),
        Reply::translation("discarded", "zh-Hans"),
        Reply::translation("Bonjour", "zh-Hans"),
    ];
    replies.extend((0..5).map(|_| Reply::translation("suite", "fr")));
    let server = Server::new(replies);
    let mut deltas = Vec::new();
    let input = format!("学\n\n{}", "文".repeat(4997));
    let result = server
        .microsoft()
        .translate(&input, "auto", "zh-CN", |text, source, target| {
            deltas.push((text.to_string(), source.to_string(), target.to_string()))
        })
        .await
        .unwrap();
    let requests = server.worker.await.unwrap();
    assert_eq!(
        (
            result.text.as_str(),
            result.source.as_str(),
            result.target.as_str()
        ),
        ("Bonjour\n\nsuitesuitesuitesuitesuite", "zh-CN", "fr")
    );
    assert_eq!(deltas.len(), 6);
    assert_eq!(
        deltas[0],
        ("Bonjour\n\n".into(), "zh-CN".into(), "fr".into())
    );
    assert!(
        deltas
            .iter()
            .all(|(_, source, target)| source == "zh-CN" && target == "fr")
    );
    assert_eq!(requests.len(), 8);
    assert_eq!(requests[1].form["fromLang"], "auto-detect");
    assert_eq!(requests[1].form["to"], "zh-Hans");
    assert_eq!(requests[2].form["text"], "学");
    for request in requests.iter().skip(2) {
        assert_eq!(request.form["fromLang"], "zh-Hans");
        assert_eq!(request.form["to"], "fr");
        assert!(request.form["text"].chars().count() <= 1000);
    }
    assert_eq!(
        requests
            .iter()
            .skip(3)
            .map(|request| request.form["text"].chars().count())
            .sum::<usize>(),
        4997
    );
}

#[tokio::test]
async fn microsoft_preserves_partial_output_and_locks_other_detected_languages() {
    let server = Server::new(vec![
        Reply::page(),
        Reply::translation("first", "es"),
        Reply::failure("429 Too Many Requests", ""),
    ]);
    let mut deltas = Vec::new();
    let input = format!("{}\n\n{}", "é".repeat(990), "é".repeat(1008));
    let result = server
        .microsoft()
        .translate(&input, "auto", "en", |text, source, target| {
            deltas.push((text.to_string(), source.to_string(), target.to_string()))
        })
        .await;
    assert_eq!(result.unwrap_err(), "quota_or_rate_limited");
    assert_eq!(deltas, [("first\n\n".into(), "auto".into(), "en".into())]);
    let requests = server.worker.await.unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2].form["fromLang"], "es");
    assert_eq!(requests[2].form["to"], "en");
}

#[tokio::test]
async fn microsoft_classifies_html_blocks_limits_and_changed_payloads() {
    for (status, body, expected) in [
        (
            "200 OK",
            "<html>CAPTCHA required</html>",
            "service_blocked_or_unavailable",
        ),
        (
            "503 Service Unavailable",
            "<html>unusual traffic</html>",
            "service_blocked_or_unavailable",
        ),
        ("429 Too Many Requests", "", "quota_or_rate_limited"),
        ("200 OK", r#"{"StatusCode":429}"#, "quota_or_rate_limited"),
        ("200 OK", "{changed", "invalid_response"),
        ("200 OK", "[]", "invalid_response"),
        ("200 OK", r#"[{"translations":[]}]"#, "invalid_response"),
        (
            "200 OK",
            r#"[{"translations":[{"text":""}],"detectedLanguage":{"language":"fr"}}]"#,
            "invalid_response",
        ),
        ("500 Server Error", "", "invalid_response"),
    ] {
        let server = Server::new(vec![Reply::page(), Reply::failure(status, body)]);
        let mut deltas = Vec::new();
        assert_eq!(
            server
                .microsoft()
                .translate("Bonjour", "auto", "zh-CN", |text, _, _| deltas
                    .push(text.to_string()))
                .await
                .unwrap_err(),
            expected,
            "{status} {body}"
        );
        assert!(deltas.is_empty());
        assert_eq!(server.worker.await.unwrap().len(), 2);
    }
    for (reply, expected) in [
        (
            Reply::failure("200 OK", "<html>CAPTCHA required</html>"),
            "service_blocked_or_unavailable",
        ),
        (
            Reply::failure("401 Unauthorized", ""),
            "service_blocked_or_unavailable",
        ),
        (
            Reply::failure("403 Forbidden", ""),
            "service_blocked_or_unavailable",
        ),
        (
            Reply::failure("200 OK", "<html>changed translator page</html>"),
            "invalid_response",
        ),
        (
            Reply::failure("200 OK", &"x".repeat(256 * 1024 + 1)),
            "invalid_response",
        ),
    ] {
        let server = Server::new(vec![reply]);
        assert_eq!(
            server
                .microsoft()
                .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
                .await
                .unwrap_err(),
            expected
        );
        assert_eq!(server.worker.await.unwrap().len(), 1);
    }
    let server = Server::new(vec![
        Reply::page(),
        Reply::failure("200 OK", &"x".repeat(256 * 1024 + 1)),
    ]);
    assert_eq!(
        server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await
            .unwrap_err(),
        "invalid_response"
    );
    assert_eq!(server.worker.await.unwrap().len(), 2);
}

#[tokio::test]
async fn microsoft_refreshes_expired_cached_sessions_and_limits_expired_refreshes() {
    let mut short_lived = Reply::page();
    short_lived.body = short_lived.body.replace("3600000", "1000");
    let server = Server::new(vec![
        short_lived,
        Reply::translation("first", "fr"),
        Reply::page(),
        Reply::translation("second", "fr"),
    ]);
    let microsoft = server.microsoft();
    assert_eq!(
        microsoft
            .translate("Bonjour", "fr", "zh-CN", |_, _, _| {})
            .await
            .unwrap()
            .text,
        "first"
    );
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(
        microsoft
            .translate("monde", "fr", "zh-CN", |_, _, _| {})
            .await
            .unwrap()
            .text,
        "second"
    );
    let requests = server.worker.await.unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests[2].headers.starts_with("GET "));
    let expired = || {
        Reply::failure(
            "200 OK",
            r#"<html><script>IG:"old";params_AbusePreventionHelper=[1,"old",60000];</script><div data-iid="translator.1"></div></html>"#,
        )
    };
    let server = Server::new(vec![expired(), expired()]);
    assert_eq!(
        server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |_, _, _| {})
            .await
            .unwrap_err(),
        "service_blocked_or_unavailable"
    );
    let requests = server.worker.await.unwrap();
    assert_eq!(requests.len(), 2);
    assert!(
        requests
            .iter()
            .all(|request| request.headers.starts_with("GET "))
    );
}

#[tokio::test(start_paused = true)]
async fn microsoft_request_times_out_at_thirty_seconds() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new(vec![Reply::page(), reply]);
    let microsoft = server.microsoft();
    let operation = tokio::spawn(async move {
        microsoft
            .translate("Bonjour", "fr", "en", |_, _, _| {})
            .await
    });
    server.observed.recv().await.unwrap();
    server.observed.recv().await.unwrap();
    tokio::time::advance(Duration::from_millis(29_999)).await;
    tokio::task::yield_now().await;
    assert!(!operation.is_finished());
    tokio::time::advance(Duration::from_millis(1)).await;
    assert_eq!(operation.await.unwrap().unwrap_err(), "network_or_timeout");
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 2);
}

#[tokio::test]
async fn microsoft_cancellation_drops_the_pending_chunk_without_late_progress() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new(vec![
        Reply::page(),
        Reply::translation("first", "fr"),
        reply,
    ]);
    let microsoft = server.microsoft();
    let (emit, mut deltas) = tokio::sync::mpsc::unbounded_channel();
    let operation = tokio::spawn(async move {
        microsoft
            .translate(&"é".repeat(1001), "fr", "en", |text, _, _| {
                emit.send(text.to_string()).unwrap();
            })
            .await
    });
    server.observed.recv().await.unwrap();
    server.observed.recv().await.unwrap();
    assert_eq!(deltas.recv().await.unwrap(), "first");
    server.observed.recv().await.unwrap();
    operation.abort();
    assert!(operation.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 3);
    assert!(deltas.try_recv().is_err());
}

#[tokio::test]
async fn microsoft_rejects_oversized_input_without_contacting_the_service() {
    let server = Server::new(Vec::new());
    assert_eq!(
        server
            .microsoft()
            .translate(&"é".repeat(5001), "auto", "zh-CN", |_, _, _| {})
            .await
            .unwrap_err(),
        "invalid_request"
    );
    assert!(server.worker.await.unwrap().is_empty());
}

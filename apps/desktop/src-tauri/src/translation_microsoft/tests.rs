use super::*;
use crate::translation_keyless::test_http::{Reply, Request, Server};
use std::time::{Duration, Instant};

impl Reply {
    fn translation(text: &str, detected: &str) -> Self {
        Self {
            status: "200 OK",
            body: serde_json::json!([{
                "detectedLanguage": {"language": detected, "score": 1},
                "translations": [{"text": text, "to": "zh-Hans"}]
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

impl Server {
    fn microsoft(&self) -> Microsoft {
        let mut microsoft = Microsoft::new().unwrap();
        microsoft.endpoint = Some(self.endpoint.clone());
        microsoft
    }
}

impl Request {
    fn text(&self) -> String {
        serde_json::from_str::<Vec<String>>(&self.body)
            .unwrap()
            .remove(0)
    }
    fn query(&self, name: &str) -> String {
        let path = self.headers.split_whitespace().nth(1).unwrap();
        Url::parse(&format!("http://localhost{path}"))
            .unwrap()
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default()
    }
}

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

#[tokio::test]
async fn microsoft_posts_edge_json_without_session_or_credentials() {
    let server = Server::new(
        "",
        vec![
            Reply::translation("你好", "fr"),
            Reply::translation("世界", "fr"),
        ],
    );
    let result = server
        .microsoft()
        .translate("Bonjour\nmonde", "auto", "zh-CN", |_, _, _| {})
        .await;
    let requests = server.worker.await.unwrap();
    assert_eq!(result.unwrap().text, "你好\n世界");
    assert_eq!(requests.len(), 2);
    let request = &requests[0];
    assert!(
        request
            .headers
            .starts_with("POST /translate/translatetext?")
    );
    let headers = request.headers.to_ascii_lowercase();
    assert!(headers.contains("host: edge.microsoft.com"));
    assert!(headers.contains("content-type: application/json"));
    assert!(!headers.contains("cookie:"));
    assert!(!headers.contains("authorization:"));
    assert!(!headers.contains("ocp-apim-subscription-key:"));
    assert!(
        request
            .headers
            .contains("to=zh-Hans&isEnterpriseClient=false")
    );
    assert!(!request.headers.contains("from="));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&request.body).unwrap(),
        serde_json::json!(["Bonjour"])
    );
    assert_eq!(requests[1].text(), "monde");
    assert_eq!(requests[1].query("from"), "fr");
    assert_eq!(requests[1].query("to"), "zh-Hans");
}

#[tokio::test]
async fn microsoft_rejects_malformed_detected_languages_before_progress() {
    for detected in ["x", "", "fr unexpected"] {
        let server = Server::new("", vec![Reply::translation("hello", detected)]);
        let mut deltas = Vec::new();
        let result = server
            .microsoft()
            .translate("Bonjour", "auto", "en", |text, _, _| {
                deltas.push(text.to_string())
            })
            .await;
        assert_eq!(result.unwrap_err(), "invalid_response");
        assert!(deltas.is_empty());
        assert_eq!(server.worker.await.unwrap().len(), 1);
    }
}

#[tokio::test]
async fn microsoft_chunks_five_thousand_characters_and_locks_french_fallback_before_deltas() {
    let mut replies = vec![
        Reply::translation("discarded", "zh-Hans"),
        Reply::translation("Bonjour", "zh-Hans"),
    ];
    replies.extend((0..5).map(|_| Reply::translation("suite", "fr")));
    let server = Server::new("", replies);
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
    assert_eq!(requests.len(), 7);
    assert_eq!(requests[0].query("from"), "");
    assert_eq!(requests[0].query("to"), "zh-Hans");
    assert_eq!(requests[1].text(), "学");
    for request in requests.iter().skip(1) {
        assert_eq!(request.query("from"), "zh-Hans");
        assert_eq!(request.query("to"), "fr");
        assert!(request.text().chars().count() <= 1000);
    }
    assert_eq!(
        requests
            .iter()
            .skip(2)
            .map(|request| request.text().chars().count())
            .sum::<usize>(),
        4997
    );
}

#[tokio::test]
async fn microsoft_prefers_unspaced_chinese_sentence_boundaries() {
    for sentence in ["你好。", "你好！", "你好？"] {
        let input = sentence.repeat(1500);
        let mut replies = Vec::new();
        replies.extend((0..5).map(|_| Reply::translation("one", "zh-Hans")));
        let server = Server::new("", replies);
        let result = server
            .microsoft()
            .translate(&input, "zh-CN", "en", |_, _, _| {})
            .await
            .unwrap();
        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 5);
        assert_eq!(requests[0].text().chars().count(), 999);
        for request in &requests[..4] {
            assert_eq!(request.text(), sentence.repeat(333));
        }
        assert_eq!(requests[4].text(), sentence.repeat(168));
        assert_eq!(result.text, "oneoneoneoneone");
    }
}

#[tokio::test]
async fn microsoft_preserves_latin_sentence_and_unicode_boundaries() {
    let mut cases = vec![
        (
            format!("{}. {}", "a".repeat(990), "b".repeat(800)),
            format!("{}.", "a".repeat(990)),
            "b".repeat(800),
            "one two",
        ),
        (
            "🗼".repeat(1800),
            "🗼".repeat(1000),
            "🗼".repeat(800),
            "onetwo",
        ),
    ];
    for punctuation in ['.', '!', '?'] {
        let sentence = format!("ab{punctuation}");
        cases.push((
            sentence.repeat(600),
            format!("{}a", sentence.repeat(333)),
            format!("b{punctuation}{}", sentence.repeat(266)),
            "onetwo",
        ));
    }
    for (input, first, second, output) in cases {
        let server = Server::new(
            "",
            vec![
                Reply::translation("one", "en"),
                Reply::translation("two", "en"),
            ],
        );
        let result = server
            .microsoft()
            .translate(&input, "fr", "en", |_, _, _| {})
            .await
            .unwrap();
        let requests = server.worker.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].text(), first);
        assert_eq!(requests[1].text(), second);
        assert_eq!(requests[1].query("from"), "fr");
        assert_eq!(result.text, output);
        assert_eq!(result.source, "fr");
    }
}

#[tokio::test]
async fn microsoft_preserves_partial_output_and_locks_other_detected_languages() {
    let server = Server::new(
        "",
        vec![
            Reply::translation("first", "es"),
            Reply::failure("429 Too Many Requests", ""),
        ],
    );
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
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].query("from"), "es");
    assert_eq!(requests[1].query("to"), "en");
}

#[tokio::test(start_paused = true)]
async fn microsoft_request_times_out_at_thirty_seconds() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new("", vec![reply]);
    let microsoft = server.microsoft();
    let operation = tokio::spawn(async move {
        microsoft
            .translate("Bonjour", "fr", "en", |_, _, _| {})
            .await
    });
    server.observed.recv().await.unwrap();
    tokio::time::advance(Duration::from_millis(29_999)).await;
    tokio::task::yield_now().await;
    assert!(!operation.is_finished());
    tokio::time::advance(Duration::from_millis(1)).await;
    assert_eq!(operation.await.unwrap().unwrap_err(), "network_or_timeout");
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 1);
}

#[tokio::test]
async fn microsoft_cancellation_drops_the_pending_chunk_without_late_progress() {
    let (release, hold) = std::sync::mpsc::channel();
    let mut reply = Reply::translation("late", "fr");
    reply.release = Some(hold);
    let mut server = Server::new("", vec![Reply::translation("first", "fr"), reply]);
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
    assert_eq!(deltas.recv().await.unwrap(), "first");
    server.observed.recv().await.unwrap();
    operation.abort();
    assert!(operation.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    assert_eq!(server.worker.await.unwrap().len(), 2);
    assert!(deltas.try_recv().is_err());
}

#[tokio::test]
async fn microsoft_rejects_oversized_input_without_contacting_the_service() {
    let server = Server::new("", Vec::new());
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

#[tokio::test]
async fn microsoft_explicit_languages_do_not_need_detection_or_returned_cookies() {
    let mut first = Reply::failure(
        "200 OK",
        r#"[{"translations":[{"text":"Bonjour","to":"fr"}]}]"#,
    );
    first.headers = "Set-Cookie: session=ignored; Path=/\r\n".into();
    let server = Server::new("", vec![first, Reply::translation("世界", "fr")]);
    let microsoft = server.microsoft();
    let result = microsoft
        .translate("你好", "zh-CN", "fr", |_, _, _| {})
        .await
        .unwrap();
    assert_eq!(
        (
            result.text.as_str(),
            result.source.as_str(),
            result.target.as_str()
        ),
        ("Bonjour", "zh-CN", "fr")
    );
    microsoft
        .translate("monde", "fr", "zh-CN", |_, _, _| {})
        .await
        .unwrap();
    let requests = server.worker.await.unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].query("from"), "zh-Hans");
    assert_eq!(requests[0].query("to"), "fr");
    assert_eq!(requests[1].query("from"), "fr");
    assert!(!requests[1].headers.to_ascii_lowercase().contains("cookie:"));
}

#[tokio::test]
async fn microsoft_rejects_redirects_without_sending_text_to_another_endpoint() {
    for location in [
        "https://edge.microsoft.com/other",
        "https://www.bing.com/translator",
        "https://other.example/",
    ] {
        let mut redirect = Reply::failure("302 Found", "");
        redirect.headers = format!("Location: {location}\r\n");
        let server = Server::new("", vec![redirect]);
        assert_eq!(
            server
                .microsoft()
                .translate("Bonjour", "fr", "en", |_, _, _| {})
                .await
                .unwrap_err(),
            "invalid_response"
        );
        assert_eq!(server.worker.await.unwrap().len(), 1);
    }
}

#[tokio::test]
async fn microsoft_classifies_failures_without_retry_or_progress() {
    for (status, body, expected) in [
        ("401 Unauthorized", "", "service_blocked_or_unavailable"),
        ("403 Forbidden", "", "service_blocked_or_unavailable"),
        ("429 Too Many Requests", "", "quota_or_rate_limited"),
        (
            "200 OK",
            r#"{"error":{"code":403,"message":"Unavailable"}}"#,
            "service_blocked_or_unavailable",
        ),
        (
            "200 OK",
            r#"[{"StatusCode":401}]"#,
            "service_blocked_or_unavailable",
        ),
        (
            "200 OK",
            r#"{"error":{"code":429}}"#,
            "quota_or_rate_limited",
        ),
        (
            "200 OK",
            r#"{"ShowCaptcha":true}"#,
            "service_blocked_or_unavailable",
        ),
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
        ("500 Server Error", "", "invalid_response"),
        ("200 OK", "{changed", "invalid_response"),
        ("200 OK", "[]", "invalid_response"),
        ("200 OK", r#"[{"translations":[]}]"#, "invalid_response"),
        (
            "200 OK",
            r#"[{"translations":[{"text":" "}],"detectedLanguage":{"language":"fr"}}]"#,
            "invalid_response",
        ),
        (
            "200 OK",
            r#"[{"translations":[{"text":"hello"}]}]"#,
            "invalid_response",
        ),
    ] {
        let server = Server::new("", vec![Reply::failure(status, body)]);
        let mut deltas = Vec::new();
        let result = server
            .microsoft()
            .translate("Bonjour", "auto", "zh-CN", |text, _, _| {
                deltas.push(text.to_string())
            })
            .await;
        assert_eq!(result.unwrap_err(), expected, "{status} {body}");
        assert!(deltas.is_empty());
        assert_eq!(server.worker.await.unwrap().len(), 1);
    }
    let server = Server::new(
        "",
        vec![Reply::failure("200 OK", &"x".repeat(256 * 1024 + 1))],
    );
    assert_eq!(
        server
            .microsoft()
            .translate("Bonjour", "fr", "en", |_, _, _| {})
            .await
            .unwrap_err(),
        "invalid_response"
    );
    assert_eq!(server.worker.await.unwrap().len(), 1);
}

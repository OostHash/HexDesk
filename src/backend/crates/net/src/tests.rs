//! Requests against a scripted server on the loopback interface.

use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;

/// One scripted answer: what to send, after how long.
struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    delay: Duration,
}

fn answer(status: u16, body: &str) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
        delay: Duration::ZERO,
    }
}

/// What the server received: the request head (lower case) and the body.
#[derive(Debug, Clone)]
struct Received {
    head: String,
    body: Vec<u8>,
}

/// Serves `answers` in order, one per connection, and records the requests.
fn serve(answers: Vec<Answer>) -> (String, Arc<Mutex<Vec<Received>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&received);
    std::thread::spawn(move || {
        for answer in answers {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            let head_end = loop {
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break None;
                }
                data.extend_from_slice(&buf[..n]);
                if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    break Some(i + 4);
                }
            };
            let Some(head_end) = head_end else { continue };
            let head = String::from_utf8_lossy(&data[..head_end]).to_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            while data.len() < head_end + length {
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
            }
            log.lock().unwrap().push(Received {
                head,
                body: data[head_end..].to_vec(),
            });

            std::thread::sleep(answer.delay);
            let mut out = format!(
                "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                answer.status,
                answer.body.len()
            );
            for (name, value) in &answer.headers {
                out.push_str(&format!("{name}: {value}\r\n"));
            }
            out.push_str("\r\n");
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.write_all(&answer.body);
        }
    });
    (url, received)
}

/// Settings for the local test server: plain HTTP and no source policies.
fn local_config() -> Config {
    Config {
        https_only: false,
        require_policy: false,
        ..Config::default()
    }
}

fn client() -> Client {
    Client::new(Config {
        retry_delays: vec![Duration::from_millis(10), Duration::from_millis(10)],
        ..local_config()
    })
}

#[test]
fn a_get_returns_status_headers_and_body_and_sends_the_user_agent() {
    let (url, received) = serve(vec![Answer {
        headers: vec![("ETag", "\"v1\"".to_string())],
        ..answer(200, "hello")
    }]);
    let response = client().send(&Request::get(format!("{url}/a"))).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"hello");
    assert_eq!(response.header("etag"), Some("\"v1\""));
    let head = &received.lock().unwrap()[0].head;
    assert!(head.starts_with("get /a "));
    assert!(head.contains(&format!(
        "user-agent: hexdesk/{}",
        env!("CARGO_PKG_VERSION")
    )));
}

#[test]
fn an_error_status_is_a_response() {
    let (url, _) = serve(vec![answer(404, "missing")]);
    let response = client().send(&Request::get(url)).unwrap();
    assert_eq!(response.status, 404);
    assert_eq!(response.body, b"missing");
}

#[test]
fn an_etag_asks_for_304() {
    let (url, received) = serve(vec![answer(304, "")]);
    let options = Options {
        etag: Some("\"v1\"".to_string()),
        ..Options::default()
    };
    let response = client().send_with(&Request::get(url), &options).unwrap();
    assert_eq!(response.status, 304);
    assert!(received.lock().unwrap()[0]
        .head
        .contains("if-none-match: \"v1\""));
}

#[test]
fn a_conditional_get_answers_none_when_the_copy_is_current() {
    let (url, received) = serve(vec![answer(304, "")]);
    let response = client()
        .get_conditional(&url, Some("\"v1\""), None)
        .unwrap();
    assert!(response.is_none());
    assert!(received.lock().unwrap()[0]
        .head
        .contains("if-none-match: \"v1\""));
}

#[test]
fn a_conditional_get_returns_a_changed_body() {
    let (url, received) = serve(vec![Answer {
        headers: vec![("ETag", "\"v2\"".to_string())],
        ..answer(200, "new")
    }]);
    let response = client()
        .get_conditional(&url, Some("\"v1\""), None)
        .unwrap()
        .expect("a new body");
    assert_eq!(response.body, b"new");
    assert_eq!(response.header("etag"), Some("\"v2\""));
    assert!(received.lock().unwrap()[0]
        .head
        .contains("if-none-match: \"v1\""));
}

#[test]
fn a_get_is_retried_after_a_temporary_server_error() {
    let (url, received) = serve(vec![answer(503, ""), answer(502, ""), answer(200, "ok")]);
    let response = client().send(&Request::get(url)).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(received.lock().unwrap().len(), 3);
}

#[test]
fn retries_stop_when_the_delays_run_out() {
    let (url, received) = serve(vec![answer(503, ""), answer(503, ""), answer(503, "")]);
    let response = client().send(&Request::get(url)).unwrap();
    assert_eq!(response.status, 503);
    assert_eq!(received.lock().unwrap().len(), 3);
}

#[test]
fn a_client_error_is_not_retried() {
    let (url, received) = serve(vec![answer(404, ""), answer(200, "")]);
    let response = client().send(&Request::get(url)).unwrap();
    assert_eq!(response.status, 404);
    assert_eq!(received.lock().unwrap().len(), 1);
}

#[test]
fn a_429_waits_for_retry_after() {
    let (url, received) = serve(vec![
        Answer {
            headers: vec![("Retry-After", "1".to_string())],
            ..answer(429, "")
        },
        answer(200, "ok"),
    ]);
    let started = Instant::now();
    let response = client().send(&Request::get(url)).unwrap();
    assert_eq!(response.status, 200);
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(received.lock().unwrap().len(), 2);
}

#[test]
fn a_post_sends_its_body_and_is_not_retried() {
    let (url, received) = serve(vec![answer(503, ""), answer(200, "")]);
    let request = Request::json(Method::Post, url, b"{\"a\":1}".to_vec());
    let response = client().send(&request).unwrap();
    assert_eq!(response.status, 503);
    let received = received.lock().unwrap();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].body, b"{\"a\":1}");
    assert!(received[0].head.contains("content-type: application/json"));
}

#[test]
fn a_slow_answer_times_out() {
    let (url, _) = serve(vec![Answer {
        delay: Duration::from_secs(2),
        ..answer(200, "late")
    }]);
    let client = Client::new(Config {
        retry_delays: Vec::new(),
        ..local_config()
    });
    let options = Options {
        timeout: Some(Duration::from_millis(300)),
        ..Options::default()
    };
    let error = client.send_with(&Request::get(url), &options).unwrap_err();
    assert!(matches!(error, NetError::Timeout { .. }), "{error:?}");
}

#[test]
fn a_body_over_the_limit_is_refused() {
    let (url, _) = serve(vec![answer(200, "0123456789")]);
    let client = Client::new(Config {
        max_body_bytes: 4,
        retry_delays: Vec::new(),
        ..local_config()
    });
    let error = client.send(&Request::get(url)).unwrap_err();
    assert!(matches!(error, NetError::BodyTooLarge { .. }), "{error:?}");
}

#[test]
fn a_refused_connection_is_a_temporary_transport_error() {
    // Bind and drop, so nothing listens on the port.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = Client::new(Config {
        retry_delays: Vec::new(),
        ..local_config()
    });
    let error = client
        .send(&Request::get(format!(
            "http://127.0.0.1:{port}/?token=secret"
        )))
        .unwrap_err();
    assert!(error.is_temporary(), "{error:?}");
    assert!(!error.to_string().contains("secret"));
}

#[test]
fn progress_reports_the_bytes_of_a_successful_body_only() {
    let big = "x".repeat(100_000);
    let (url, _) = serve(vec![answer(200, &big), answer(404, "missing")]);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let options = Options {
        progress: Some(Progress::new(move |bytes| log.lock().unwrap().push(bytes))),
        ..Options::default()
    };
    let client = policed(local_policy(MIB));
    let response = client.send_with(&Request::get(&url), &options).unwrap();
    assert_eq!(response.body.len(), 100_000);
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.last(), Some(&100_000));
        assert!(seen.windows(2).all(|w| w[0] < w[1]));
    }
    seen.lock().unwrap().clear();
    let response = client.send_with(&Request::get(&url), &options).unwrap();
    assert_eq!(response.status, 404);
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_body_over_the_limit_is_refused_while_reporting_progress() {
    let (url, _) = serve(vec![answer(200, "too large")]);
    let options = Options {
        progress: Some(Progress::new(|_| {})),
        ..Options::default()
    };
    let error = policed(local_policy(4))
        .send_with(&Request::get(&url), &options)
        .unwrap_err();
    assert!(
        matches!(error, NetError::BodyTooLarge { limit: 4, .. }),
        "{error:?}"
    );
}

#[test]
fn a_limited_host_spaces_its_requests() {
    let (url, _) = serve(vec![answer(200, ""), answer(200, "")]);
    let client = client();
    client.limit(RateLimit {
        host: "127.0.0.1".into(),
        path_prefix: None,
        count: 1,
        window: Duration::from_millis(300),
    });
    let started = Instant::now();
    client.send(&Request::get(format!("{url}/a"))).unwrap();
    client.send(&Request::get(format!("{url}/b"))).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(300));
}

/// Keeps the user agent of the WebSocket upgrade request.
struct RecordAgent(Arc<Mutex<String>>);

impl tungstenite::handshake::server::Callback for RecordAgent {
    fn on_request(
        self,
        request: &tungstenite::handshake::server::Request,
        response: tungstenite::handshake::server::Response,
    ) -> Result<
        tungstenite::handshake::server::Response,
        tungstenite::handshake::server::ErrorResponse,
    > {
        *self.0.lock().unwrap() = request
            .headers()
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        Ok(response)
    }
}

#[test]
fn a_socket_sends_and_reads_text_with_the_user_agent() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    let agent = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&agent);
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept_hdr(stream, RecordAgent(seen)).unwrap();
        let message = ws.read().unwrap();
        ws.send(message).unwrap();
    });

    let mut socket = client().open_socket(&url, Duration::from_secs(5)).unwrap();
    socket.send_text("ping".to_string()).unwrap();
    assert_eq!(socket.read_text().unwrap().as_deref(), Some("ping"));
    socket.close();
    assert!(agent.lock().unwrap().starts_with("HexDesk/"));
}

#[test]
fn a_socket_read_times_out_when_nothing_arrives() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let _ws = tungstenite::accept(stream).unwrap();
        std::thread::sleep(Duration::from_secs(2));
    });

    let mut socket = client()
        .open_socket(&url, Duration::from_millis(300))
        .unwrap();
    let error = socket.read_text().unwrap_err();
    assert!(matches!(error, NetError::Timeout { .. }), "{error:?}");
}

/// A client that only allows the local test server's host, as production
/// clients only allow their sources.
fn policed(policy: SourcePolicy) -> Client {
    let client = Client::new(Config {
        retry_delays: Vec::new(),
        https_only: false,
        ..Config::default()
    });
    client.allow(policy);
    client
}

fn local_policy(max_body_bytes: u64) -> SourcePolicy {
    SourcePolicy::new("local", "127.0.0.1", None, max_body_bytes)
}

fn redirect(to: &str) -> Answer {
    Answer {
        headers: vec![("Location", to.to_string())],
        ..answer(302, "")
    }
}

#[test]
fn a_production_client_refuses_plain_http_before_connecting() {
    let (url, received) = serve(vec![answer(200, "hello")]);
    let client = Client::new(Config::default());
    client.allow(local_policy(MIB));
    let error = client.send(&Request::get(url)).unwrap_err();
    assert!(matches!(error, NetError::Refused { .. }), "{error:?}");
    assert!(!error.is_temporary());
    assert!(received.lock().unwrap().is_empty());
}

#[test]
fn a_url_no_policy_covers_is_refused() {
    let (url, received) = serve(vec![answer(200, "hello")]);
    let client = policed(SourcePolicy::new(
        "other",
        "127.0.0.1",
        Some("/allowed/"),
        MIB,
    ));
    let error = client.send(&Request::get(format!("{url}/a"))).unwrap_err();
    assert!(matches!(error, NetError::Refused { .. }), "{error:?}");
    assert!(received.lock().unwrap().is_empty());
}

#[test]
fn a_covered_url_is_sent() {
    let (url, _) = serve(vec![answer(200, "hello")]);
    let client = policed(SourcePolicy::new(
        "local",
        "127.0.0.1",
        Some("/allowed/"),
        MIB,
    ));
    let response = client
        .send(&Request::get(format!("{url}/allowed/a")))
        .unwrap();
    assert_eq!(response.body, b"hello");
}

#[test]
fn a_body_over_the_source_limit_is_refused() {
    let (url, _) = serve(vec![answer(200, "0123456789")]);
    let error = policed(local_policy(4))
        .send(&Request::get(url))
        .unwrap_err();
    assert!(
        matches!(error, NetError::BodyTooLarge { limit: 4, .. }),
        "{error:?}"
    );
}

#[test]
fn a_redirect_on_the_same_source_is_followed() {
    let (url, received) = serve(vec![redirect("/b"), answer(200, "moved")]);
    let response = policed(local_policy(MIB))
        .send(&Request::get(format!("{url}/a")))
        .unwrap();
    assert_eq!(response.body, b"moved");
    let received = received.lock().unwrap();
    assert!(received[1].head.starts_with("get /b "));
}

#[test]
fn a_redirect_to_another_host_is_refused() {
    let (url, received) = serve(vec![redirect("http://localhost/x"), answer(200, "")]);
    let error = policed(local_policy(MIB))
        .send(&Request::get(url))
        .unwrap_err();
    assert!(matches!(error, NetError::Refused { .. }), "{error:?}");
    assert_eq!(received.lock().unwrap().len(), 1);
}

#[test]
fn a_redirect_to_a_listed_host_is_allowed() {
    // Refused only for want of a server: the check passed the policy.
    let (url, _) = serve(vec![redirect("http://localhost:9/x")]);
    let client = policed(local_policy(MIB).redirecting_to(&["localhost"]));
    let error = client.send(&Request::get(url)).unwrap_err();
    assert!(!matches!(error, NetError::Refused { .. }), "{error:?}");
}

#[test]
fn a_redirect_loop_stops() {
    let loops = (0..7).map(|_| redirect("/again")).collect();
    let (url, received) = serve(loops);
    let client = Client::new(Config {
        max_redirects: 3,
        retry_delays: Vec::new(),
        https_only: false,
        ..Config::default()
    });
    client.allow(local_policy(MIB));
    let error = client.send(&Request::get(url)).unwrap_err();
    assert!(
        matches!(&error, NetError::Refused { reason, .. } if reason.contains("too many")),
        "{error:?}"
    );
    assert_eq!(received.lock().unwrap().len(), 4);
}

#[test]
fn credentials_do_not_follow_a_redirect_to_another_host() {
    let request = Request::get("https://api.example.org/a")
        .header("Authorization", "Bearer secret")
        .header("Cookie", "jwt=secret")
        .header("Accept", "application/json");

    let same = redirected(request.clone(), "https://api.example.org/b".to_string());
    assert_eq!(same.headers.len(), 3);

    let other = redirected(request, "https://cdn.example.org/b".to_string());
    assert_eq!(other.url, "https://cdn.example.org/b");
    assert_eq!(
        other.headers,
        vec![("Accept".to_string(), "application/json".to_string())]
    );
}

#[test]
fn a_cut_off_body_is_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let _ = stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n01234");
    });
    let error = policed(local_policy(MIB))
        .send(&Request::get(url))
        .unwrap_err();
    assert!(matches!(error, NetError::Transport { .. }), "{error:?}");
}

#[test]
fn a_production_client_refuses_a_plain_websocket() {
    let client = Client::new(Config::default());
    client.allow(local_policy(MIB));
    let Err(error) = client.open_socket("ws://127.0.0.1:9/socket", Duration::from_secs(1)) else {
        panic!("a plain WebSocket was opened");
    };
    assert!(matches!(error, NetError::Refused { .. }), "{error:?}");
}

#[test]
fn a_socket_message_over_the_source_limit_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let _ = ws.send(tungstenite::Message::Text("x".repeat(64).into()));
        std::thread::sleep(Duration::from_millis(500));
    });
    let mut socket = policed(local_policy(16))
        .open_socket(&url, Duration::from_secs(5))
        .unwrap();
    let error = socket.read_text().unwrap_err();
    assert!(matches!(error, NetError::Transport { .. }), "{error:?}");
}

#[test]
fn the_body_limit_counts_decompressed_bytes() {
    use flate2::{write::GzEncoder, Compression};
    // 1 MiB of zeros compresses to about a kilobyte.
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&vec![0u8; MIB as usize]).unwrap();
    let compressed = encoder.finish().unwrap();
    assert!(compressed.len() < 16 * 1024);

    let (url, _) = serve(vec![Answer {
        headers: vec![("Content-Encoding", "gzip".to_string())],
        body: compressed,
        ..answer(200, "")
    }]);
    let error = policed(local_policy(64 * 1024))
        .send(&Request::get(url))
        .unwrap_err();
    assert!(matches!(error, NetError::BodyTooLarge { .. }), "{error:?}");
}

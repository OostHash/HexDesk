//! Live connections against a scripted WebSocket server on the loopback
//! interface.

use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use tungstenite::handshake::server::{Callback, ErrorResponse, Request, Response};
use tungstenite::{Message, WebSocket};

use super::*;
use crate::{Client, Config};

/// One scripted connection: what the server does once it has accepted it.
type Script = Box<dyn FnOnce(WebSocket<TcpStream>) + Send>;

/// Accepts the upgrade with sub-protocol `wfm` and records what the client
/// asked for.
struct AcceptWfm(Arc<Mutex<Vec<String>>>);

impl Callback for AcceptWfm {
    fn on_request(
        self,
        request: &Request,
        mut response: Response,
    ) -> Result<Response, ErrorResponse> {
        let asked = request
            .headers()
            .get("sec-websocket-protocol")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        self.0.lock().unwrap().push(asked);
        response
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", "wfm".parse().unwrap());
        Ok(response)
    }
}

/// Serves `scripts` in order, one per connection. Returns the URL and the
/// sub-protocols the client asked for.
fn serve(scripts: Vec<Script>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    std::thread::spawn(move || {
        for script in scripts {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let ws = tungstenite::accept_hdr(stream, AcceptWfm(Arc::clone(&log))).unwrap();
            script(ws);
        }
    });
    (url, asked)
}

fn text(ws: &mut WebSocket<TcpStream>) -> String {
    loop {
        match ws.read().unwrap() {
            Message::Text(text) => return text.as_str().to_string(),
            _ => continue,
        }
    }
}

/// Keeps reading, which answers pings, until the client goes away.
fn listen(mut ws: WebSocket<TcpStream>) {
    while ws.read().is_ok() {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Opened,
    Text(String),
    State(LiveState),
}

/// Sends `opening` on every connect while `opens` lasts, reports every call
/// and stops on the text `bye`.
struct Recorder {
    events: Sender<Event>,
    opening: Vec<String>,
    opens: u32,
}

impl LiveHandler for Recorder {
    fn on_open(&mut self) -> Option<Vec<String>> {
        if self.opens == 0 {
            return None;
        }
        self.opens -= 1;
        let _ = self.events.send(Event::Opened);
        Some(self.opening.clone())
    }

    fn on_text(&mut self, text: String) -> Flow {
        let stop = text == "bye";
        let _ = self.events.send(Event::Text(text));
        if stop {
            Flow::Stop
        } else {
            Flow::Continue
        }
    }

    fn on_state(&mut self, state: &LiveState) {
        let _ = self.events.send(Event::State(state.clone()));
    }
}

fn options() -> LiveOptions {
    LiveOptions {
        protocol: Some("wfm".to_string()),
        timeout: Duration::from_secs(2),
        idle_timeout: Duration::from_secs(5),
        backoff: Backoff {
            first: Duration::from_millis(50),
            max: Duration::from_millis(200),
            stable_after: Duration::from_secs(60),
        },
    }
}

fn open(url: &str, options: LiveOptions, opening: &[&str], opens: u32) -> (Live, Receiver<Event>) {
    let client = Client::new(Config {
        https_only: false,
        require_policy: false,
        ..Config::default()
    });
    let (events, inbox) = mpsc::channel();
    let handler = Recorder {
        events,
        opening: opening.iter().map(ToString::to_string).collect(),
        opens,
    };
    (client.open_live(url, options, handler).unwrap(), inbox)
}

/// Waits for the first event `wanted` accepts, failing after five seconds.
fn until(inbox: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match inbox.recv_timeout(left) {
            Ok(event) if wanted(&event) => return event,
            Ok(_) => {}
            Err(_) => panic!("the expected event did not come"),
        }
    }
}

fn waiting(event: &Event) -> Option<(u32, &str)> {
    match event {
        Event::State(LiveState::Waiting {
            failures, reason, ..
        }) => Some((*failures, reason.as_str())),
        _ => None,
    }
}

#[test]
fn the_wait_doubles_up_to_its_maximum() {
    let backoff = Backoff {
        first: Duration::from_secs(1),
        max: Duration::from_secs(30),
        stable_after: Duration::from_secs(60),
    };
    let waits: Vec<u64> = (1..=7).map(|n| backoff.delay(n).as_secs()).collect();
    assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
    assert_eq!(backoff.delay(0), Duration::from_secs(1));
    assert_eq!(backoff.delay(u32::MAX), Duration::from_secs(30));
}

#[test]
fn a_connection_asks_for_its_protocol_sends_its_opening_and_carries_text() {
    let (url, asked) = serve(vec![Box::new(|mut ws| {
        assert_eq!(text(&mut ws), "sign in");
        ws.send(Message::text("welcome")).unwrap();
        let echo = text(&mut ws);
        ws.send(Message::text(echo)).unwrap();
        listen(ws);
    })]);

    let (live, events) = open(&url, options(), &["sign in"], 1);
    until(&events, |e| *e == Event::State(LiveState::Open));
    until(&events, |e| *e == Event::Text("welcome".into()));
    live.send("echo me".to_string()).unwrap();
    until(&events, |e| *e == Event::Text("echo me".into()));
    live.close();

    until(&events, |e| *e == Event::State(LiveState::Closed));
    assert_eq!(*asked.lock().unwrap(), ["wfm"]);
}

#[test]
fn a_dropped_connection_connects_again_and_sends_its_opening_again() {
    let (url, _) = serve(vec![
        Box::new(|mut ws| {
            assert_eq!(text(&mut ws), "sign in");
            ws.close(None).unwrap();
            let _ = ws.flush();
        }),
        Box::new(|mut ws| {
            assert_eq!(text(&mut ws), "sign in");
            ws.send(Message::text("again")).unwrap();
            listen(ws);
        }),
    ]);

    let (live, events) = open(&url, options(), &["sign in"], 2);
    let lost = until(&events, |e| waiting(e).is_some());
    assert_eq!(
        waiting(&lost),
        Some((1, "the server closed the connection"))
    );
    until(&events, |e| *e == Event::Opened);
    until(&events, |e| *e == Event::Text("again".into()));
    live.close();
}

#[test]
fn failed_attempts_count_up_until_a_connection_stays_open() {
    let drop_at_once: fn(WebSocket<TcpStream>) = |mut ws| {
        let _ = ws.close(None);
        let _ = ws.flush();
    };
    let (url, _) = serve(vec![
        Box::new(drop_at_once),
        Box::new(drop_at_once),
        Box::new(|mut ws| {
            std::thread::sleep(Duration::from_millis(400));
            let _ = ws.close(None);
            let _ = ws.flush();
        }),
        Box::new(listen),
    ]);
    let options = LiveOptions {
        backoff: Backoff {
            stable_after: Duration::from_millis(300),
            ..options().backoff
        },
        ..options()
    };

    let (live, events) = open(&url, options, &[], 4);
    let failures: Vec<u32> = (0..3)
        .map(|_| {
            waiting(&until(&events, |e| waiting(e).is_some()))
                .unwrap()
                .0
        })
        .collect();
    assert_eq!(failures, [1, 2, 1]);
    live.close();
}

#[test]
fn a_quiet_connection_that_does_not_answer_pings_is_dropped() {
    let (url, _) = serve(vec![
        Box::new(|ws| {
            std::thread::sleep(Duration::from_secs(1));
            drop(ws);
        }),
        Box::new(listen),
    ]);
    let options = LiveOptions {
        idle_timeout: Duration::from_millis(600),
        ..options()
    };

    let (live, events) = open(&url, options, &[], 2);
    let lost = until(&events, |e| waiting(e).is_some());
    let (_, reason) = waiting(&lost).unwrap();
    assert!(reason.starts_with("nothing received for"), "{reason}");
    live.close();
}

#[test]
fn a_quiet_connection_that_answers_pings_stays_open() {
    let (url, _) = serve(vec![Box::new(listen)]);
    let options = LiveOptions {
        idle_timeout: Duration::from_millis(600),
        ..options()
    };

    let (live, events) = open(&url, options, &[], 1);
    until(&events, |e| *e == Event::State(LiveState::Open));
    std::thread::sleep(Duration::from_millis(1_500));
    live.close();
    let seen: Vec<Event> = events.try_iter().collect();
    assert!(!seen.iter().any(|e| waiting(e).is_some()), "{seen:?}");
}

#[test]
fn the_handler_can_close_the_connection_for_good() {
    let (url, _) = serve(vec![Box::new(|mut ws| {
        ws.send(Message::text("bye")).unwrap();
        listen(ws);
    })]);

    let (_live, events) = open(&url, options(), &[], 5);
    until(&events, |e| *e == Event::Text("bye".into()));
    until(&events, |e| *e == Event::State(LiveState::Closed));
    let later: Vec<Event> = events.try_iter().collect();
    assert!(!later.contains(&Event::Opened), "{later:?}");
}

#[test]
fn a_handler_without_an_opening_closes_the_connection_for_good() {
    let (url, _) = serve(vec![Box::new(listen)]);

    let (_live, events) = open(&url, options(), &[], 0);
    until(&events, |e| *e == Event::State(LiveState::Closed));
    let seen: Vec<Event> = events.try_iter().collect();
    assert!(!seen.iter().any(|e| waiting(e).is_some()), "{seen:?}");
}

#[test]
fn a_message_sent_while_waiting_to_reconnect_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    drop(listener);
    let options = LiveOptions {
        backoff: Backoff {
            first: Duration::from_secs(5),
            ..options().backoff
        },
        ..options()
    };

    let (live, events) = open(&url, options, &[], 1);
    until(&events, |e| waiting(e).is_some());
    let error = live.send("too early".to_string()).unwrap_err();
    assert!(error.to_string().contains("not open"), "{error}");
    live.close();
    until(&events, |e| *e == Event::State(LiveState::Closed));
}

#[test]
fn a_server_without_the_protocol_is_not_used() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/socket", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            let _ = tungstenite::accept(stream).map(listen);
        }
    });

    let (live, events) = open(&url, options(), &[], 1);
    let lost = until(&events, |e| waiting(e).is_some());
    let (_, reason) = waiting(&lost).unwrap();
    assert!(reason.contains("handshake failed"), "{reason}");
    live.close();
}

#[test]
fn a_production_client_refuses_a_plain_live_connection() {
    let client = Client::new(Config::default());
    let (events, _) = mpsc::channel();
    let handler = Recorder {
        events,
        opening: Vec::new(),
        opens: 1,
    };
    let Err(error) = client.open_live("ws://127.0.0.1:9/socket", options(), handler) else {
        panic!("a plain WebSocket was opened");
    };
    assert!(matches!(error, NetError::Refused { .. }), "{error:?}");
}

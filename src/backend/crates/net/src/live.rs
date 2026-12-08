//! WebSocket connections that stay open.
//!
//! A [`Live`] connection runs on its own thread. It connects, sends the
//! opening messages its [`LiveHandler`] gives it, hands every text message to
//! the handler, and connects again with [`Backoff`] when the connection drops
//! or goes quiet. The handler gives the opening messages on every connect, so
//! credentials stay with the application.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::error::strip_query;
use crate::socket::{Frame, Socket};
use crate::NetError;

/// How long a read waits before the thread looks at its commands again. A
/// message the owner sends waits at most this long.
const POLL: Duration = Duration::from_millis(200);

/// How a [`Live`] connection behaves.
#[derive(Debug, Clone)]
pub struct LiveOptions {
    /// The sub-protocol to ask for, when the server requires one.
    pub protocol: Option<String>,
    /// Bounds connecting and every write.
    pub timeout: Duration,
    /// With nothing received for this long, the connection counts as lost.
    /// A ping goes out after half of it, so a quiet server still answers.
    pub idle_timeout: Duration,
    pub backoff: Backoff,
}

/// The waits between attempts to connect: doubling from `first` up to
/// `max`. A connection that stayed open for `stable_after` starts over at
/// `first`, so a server that accepts and then drops every connection is not
/// retried at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    pub first: Duration,
    pub max: Duration,
    pub stable_after: Duration,
}

impl Backoff {
    /// The wait after `failures` failed attempts in a row.
    pub fn delay(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.first.saturating_mul(1 << doublings).min(self.max)
    }
}

/// Where a [`Live`] connection is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveState {
    Connecting,
    /// Connected, with the opening messages sent.
    Open,
    /// Lost or not reached. The next attempt follows after `retry_in`.
    Waiting {
        failures: u32,
        retry_in: Duration,
        reason: String,
    },
    /// Closed for good, by the owner or the handler.
    Closed,
}

/// What a [`Live`] connection does after a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// Drop this connection and connect again after the backoff.
    Reconnect,
    /// Close the connection for good.
    Stop,
}

/// The application side of a [`Live`] connection. Its methods run on the
/// connection's thread.
pub trait LiveHandler: Send + 'static {
    /// The messages to send right after each connect, such as a sign-in.
    /// `None` closes the connection for good.
    fn on_open(&mut self) -> Option<Vec<String>>;
    /// A text message from the server.
    fn on_text(&mut self, text: String) -> Flow;
    /// The connection moved to `state`.
    fn on_state(&mut self, state: &LiveState);
}

enum Command {
    Send(String, Sender<Result<(), NetError>>),
    Reconnect,
    Close,
}

/// A WebSocket connection that stays open until it is closed or dropped.
pub struct Live {
    /// The URL without its query string, for errors.
    url: String,
    timeout: Duration,
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Live {
    /// Starts the connection's thread. The caller has checked `url` against
    /// its source policy.
    pub(crate) fn start(
        url: String,
        user_agent: String,
        max_message_bytes: u64,
        options: LiveOptions,
        handler: impl LiveHandler,
    ) -> Result<Live, NetError> {
        let (commands, inbox) = mpsc::channel();
        let timeout = options.timeout;
        let shown = strip_query(&url).to_string();
        let connection = Connection {
            shown: shown.clone(),
            url,
            user_agent,
            max_message_bytes,
            options,
        };
        let thread = std::thread::Builder::new()
            .name("hexdesk-net-live".to_string())
            .spawn(move || connection.run(handler, &inbox))
            .map_err(|e| NetError::Transport {
                url: shown.clone(),
                message: format!("connection thread could not start: {e}"),
            })?;
        Ok(Live {
            url: shown,
            timeout,
            commands,
            thread: Some(thread),
        })
    }

    /// Sends a text message while the connection is open or opening. It fails
    /// while the connection waits to reconnect or is closed: a message is
    /// never kept for a later connection.
    pub fn send(&self, text: String) -> Result<(), NetError> {
        let (reply, answer) = mpsc::channel();
        if self.commands.send(Command::Send(text, reply)).is_err() {
            return Err(not_open(&self.url));
        }
        // An attempt to connect may be under way, which takes at most the
        // timeout, and the write after it as long again.
        match answer.recv_timeout(self.timeout * 2 + POLL) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(NetError::Timeout {
                url: self.url.clone(),
            }),
            Err(RecvTimeoutError::Disconnected) => Err(not_open(&self.url)),
        }
    }

    /// Drops the current connection, or ends the wait for the next attempt,
    /// and connects again at once.
    pub fn reconnect(&self) {
        let _ = self.commands.send(Command::Reconnect);
    }

    /// Closes the connection, telling the server, and waits for its thread.
    pub fn close(mut self) {
        let _ = self.commands.send(Command::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Close);
    }
}

/// How one connection ended.
enum End {
    Closed,
    Lost { reason: String, at_once: bool },
}

impl End {
    fn lost(reason: impl Into<String>) -> End {
        End::Lost {
            reason: reason.into(),
            at_once: false,
        }
    }
}

struct Connection {
    url: String,
    /// The URL without its query string, for errors and the log.
    shown: String,
    user_agent: String,
    max_message_bytes: u64,
    options: LiveOptions,
}

impl Connection {
    fn run(self, mut handler: impl LiveHandler, inbox: &Receiver<Command>) {
        let mut failures = 0u32;
        loop {
            handler.on_state(&LiveState::Connecting);
            let opened = Socket::open(
                &self.url,
                &self.user_agent,
                self.options.timeout,
                self.max_message_bytes,
                self.options.protocol.as_deref(),
            );
            let (reason, at_once) = match opened {
                Err(e) => (e.to_string(), false),
                Ok(socket) => {
                    let started = Instant::now();
                    match self.serve(socket, &mut handler, inbox) {
                        End::Closed => break,
                        End::Lost { reason, at_once } => {
                            if started.elapsed() >= self.options.backoff.stable_after {
                                failures = 0;
                            }
                            (reason, at_once)
                        }
                    }
                }
            };
            failures = failures.saturating_add(1);
            let retry_in = if at_once {
                Duration::ZERO
            } else {
                self.options.backoff.delay(failures)
            };
            tracing::debug!(
                target: "hexdesk::net",
                url = self.shown,
                failures,
                retry_in_ms = retry_in.as_millis() as u64,
                reason,
                "live connection lost"
            );
            handler.on_state(&LiveState::Waiting {
                failures,
                retry_in,
                reason,
            });
            if !self.wait(retry_in, inbox) {
                break;
            }
        }
        handler.on_state(&LiveState::Closed);
    }

    /// Runs one connection until it ends.
    fn serve(
        &self,
        mut socket: Socket,
        handler: &mut impl LiveHandler,
        inbox: &Receiver<Command>,
    ) -> End {
        let Some(opening) = handler.on_open() else {
            socket.close();
            return End::Closed;
        };
        for text in opening {
            if let Err(e) = socket.send_text(text) {
                return End::lost(e.to_string());
            }
        }
        if let Err(e) = socket.set_read_timeout(POLL) {
            socket.close();
            return End::lost(e.to_string());
        }
        handler.on_state(&LiveState::Open);

        let mut heard = Instant::now();
        let mut pinged = false;
        loop {
            loop {
                match inbox.try_recv() {
                    Ok(Command::Send(text, reply)) => {
                        let sent = socket.send_text(text);
                        let failed = sent.as_ref().err().map(ToString::to_string);
                        let _ = reply.send(sent);
                        if let Some(reason) = failed {
                            return End::lost(reason);
                        }
                    }
                    Ok(Command::Reconnect) => {
                        socket.close();
                        return End::Lost {
                            reason: "reconnect asked".to_string(),
                            at_once: true,
                        };
                    }
                    Ok(Command::Close) | Err(TryRecvError::Disconnected) => {
                        socket.close();
                        return End::Closed;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }

            match socket.read_frame() {
                Ok(Frame::Text(text)) => {
                    heard = Instant::now();
                    pinged = false;
                    match handler.on_text(text) {
                        Flow::Continue => {}
                        Flow::Reconnect => {
                            socket.close();
                            return End::lost("the handler asked to reconnect");
                        }
                        Flow::Stop => {
                            socket.close();
                            return End::Closed;
                        }
                    }
                }
                Ok(Frame::Other) => {
                    heard = Instant::now();
                    pinged = false;
                }
                Ok(Frame::Closed) => return End::lost("the server closed the connection"),
                Err(NetError::Timeout { .. }) => {}
                Err(e) => return End::lost(e.to_string()),
            }

            let quiet = heard.elapsed();
            if quiet >= self.options.idle_timeout {
                socket.close();
                return End::lost(format!("nothing received for {} ms", quiet.as_millis()));
            }
            if !pinged && quiet >= self.options.idle_timeout / 2 {
                if let Err(e) = socket.ping() {
                    return End::lost(e.to_string());
                }
                pinged = true;
            }
        }
    }

    /// Waits `delay` before the next attempt, answering the owner meanwhile.
    /// False when the connection is to close.
    fn wait(&self, delay: Duration, inbox: &Receiver<Command>) -> bool {
        let until = Instant::now() + delay;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            match inbox.recv_timeout(left) {
                Ok(Command::Send(_, reply)) => {
                    let _ = reply.send(Err(not_open(&self.shown)));
                }
                Ok(Command::Reconnect) | Err(RecvTimeoutError::Timeout) => return true,
                Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
}

fn not_open(url: &str) -> NetError {
    NetError::Transport {
        url: url.to_string(),
        message: "the connection is not open".to_string(),
    }
}

#[cfg(test)]
mod tests;

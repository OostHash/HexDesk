//! WebSocket connections.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::error::strip_query;
use crate::{tls, NetError};

/// An open WebSocket connection. Reads and writes give up after the timeout
/// the connection was opened with.
pub struct Socket {
    url: String,
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
}

impl Socket {
    /// Opens a connection to a `ws://` or `wss://` URL with the given user
    /// agent. Some servers refuse the upgrade without one, and the
    /// WebSocket library sends none by default. Messages and frames larger
    /// than `max_message_bytes` are refused. With a `protocol`, the server
    /// has to accept that sub-protocol.
    pub(crate) fn open(
        url: &str,
        user_agent: &str,
        timeout: Duration,
        max_message_bytes: u64,
        protocol: Option<&str>,
    ) -> Result<Socket, NetError> {
        let fail = |step: &str, e: &dyn std::fmt::Display| NetError::Transport {
            url: strip_query(url).to_string(),
            message: format!("{step}: {e}"),
        };

        let mut request = url.into_client_request().map_err(|e| NetError::Invalid {
            url: strip_query(url).to_string(),
            message: e.to_string(),
        })?;
        let user_agent = tungstenite::http::HeaderValue::from_str(user_agent).map_err(|e| {
            NetError::Invalid {
                url: strip_query(url).to_string(),
                message: e.to_string(),
            }
        })?;
        request.headers_mut().insert("User-Agent", user_agent);
        if let Some(protocol) = protocol {
            let protocol = tungstenite::http::HeaderValue::from_str(protocol).map_err(|e| {
                NetError::Invalid {
                    url: strip_query(url).to_string(),
                    message: e.to_string(),
                }
            })?;
            request
                .headers_mut()
                .insert("Sec-WebSocket-Protocol", protocol);
        }

        let uri = request.uri();
        let host = uri.host().unwrap_or_default().to_string();
        let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("ws") {
            80
        } else {
            443
        });
        let addr = (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|e| fail("DNS lookup failed", &e))?
            .next()
            .ok_or_else(|| fail("DNS lookup failed", &"no address"))?;
        let tcp = TcpStream::connect_timeout(&addr, timeout).map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut {
                NetError::Timeout {
                    url: strip_query(url).to_string(),
                }
            } else {
                fail("connection failed", &e)
            }
        })?;
        tcp.set_read_timeout(Some(timeout)).ok();
        tcp.set_write_timeout(Some(timeout)).ok();

        let max = usize::try_from(max_message_bytes).unwrap_or(usize::MAX);
        let config = WebSocketConfig::default()
            .max_message_size(Some(max))
            .max_frame_size(Some(max));
        let connector = tls::for_sockets().map_err(|e| fail("TLS could not be set up", &e))?;
        let (ws, _) =
            tungstenite::client_tls_with_config(request, tcp, Some(config), Some(connector))
                .map_err(|e| fail("handshake failed", &e))?;
        Ok(Socket {
            url: strip_query(url).to_string(),
            ws,
        })
    }

    /// Sends a text message.
    pub fn send_text(&mut self, text: String) -> Result<(), NetError> {
        self.ws
            .send(Message::Text(text.into()))
            .map_err(|e| self.error("message could not be sent", e))
    }

    /// Waits for the next message. Text arrives as `Some`; other frames, such
    /// as pings, as `None`.
    pub fn read_text(&mut self) -> Result<Option<String>, NetError> {
        match self.ws.read() {
            Ok(Message::Text(text)) => Ok(Some(text.as_str().to_string())),
            Ok(_) => Ok(None),
            Err(e) => Err(self.error("message could not be read", e)),
        }
    }

    /// Waits for the next frame, up to the read timeout.
    pub(crate) fn read_frame(&mut self) -> Result<Frame, NetError> {
        match self.ws.read() {
            Ok(Message::Text(text)) => Ok(Frame::Text(text.as_str().to_string())),
            Ok(Message::Close(_))
            | Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                Ok(Frame::Closed)
            }
            Ok(_) => Ok(Frame::Other),
            Err(e) => Err(self.error("message could not be read", e)),
        }
    }

    /// Sends a ping. The server's pong arrives as [`Frame::Other`].
    pub(crate) fn ping(&mut self) -> Result<(), NetError> {
        self.ws
            .send(Message::Ping(Default::default()))
            .map_err(|e| self.error("ping could not be sent", e))
    }

    /// Changes how long a read waits. Writes keep the connection's timeout.
    pub(crate) fn set_read_timeout(&mut self, timeout: Duration) -> Result<(), NetError> {
        let set = match self.ws.get_ref() {
            MaybeTlsStream::Plain(tcp) => tcp.set_read_timeout(Some(timeout)),
            MaybeTlsStream::Rustls(tls) => tls.get_ref().set_read_timeout(Some(timeout)),
            _ => Ok(()),
        };
        set.map_err(|e| NetError::Transport {
            url: self.url.clone(),
            message: format!("read timeout could not be set: {e}"),
        })
    }

    /// Closes the connection, telling the server first.
    pub fn close(mut self) {
        let _ = self.ws.close(None);
        let _ = self.ws.flush();
    }

    fn error(&self, step: &str, e: tungstenite::Error) -> NetError {
        let timed_out = matches!(
            &e,
            tungstenite::Error::Io(io) if matches!(
                io.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            )
        );
        if timed_out {
            NetError::Timeout {
                url: self.url.clone(),
            }
        } else {
            NetError::Transport {
                url: self.url.clone(),
                message: format!("{step}: {e}"),
            }
        }
    }
}

/// What [`Socket::read_frame`] got.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    Text(String),
    /// Any other frame, such as a ping, a pong or binary data.
    Other,
    /// The server closed the connection.
    Closed,
}

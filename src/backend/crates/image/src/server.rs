//! The local HTTP server that hands cached images to the frontend.
//!
//! It is a minimal HTTP/1.1 file server: `GET /{filename}` from the cache
//! folder, with keep-alive so one browser connection serves many images. It
//! serves only plain image names whose file is a PNG, JPEG or WebP, with the
//! type the file's own bytes give, and lets only the app's own origin read
//! the pixels.

use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::cache::ImageCache;
use crate::check::image_type;
use crate::source::is_plain_name;

/// Longest request head we accept; image requests are well under 2 KB.
const MAX_HEAD: usize = 16 * 1024;
/// A browser keeps idle connections around; close ours after this long.
const IDLE: std::time::Duration = std::time::Duration::from_secs(15);

/// Serves cached images on `listener` until it fails: `GET /{filename}` from
/// the cache folder, one connection at a time, forever. A request whose
/// `Origin` is `app_origin` may read the image's pixels.
///
/// It reads each request up to the blank line after the headers. Reading only
/// a fixed number of bytes and closing the socket after one response does not
/// work: Chromium's image requests are often longer, and closing a socket with
/// unread data makes Windows send a reset (ERR_CONNECTION_RESET).
pub async fn serve(listener: TcpListener, cache: ImageCache, app_origin: Option<String>) {
    let cache = Arc::new(cache);
    let app_origin = Arc::new(app_origin);
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let cache = Arc::clone(&cache);
        let app_origin = Arc::clone(&app_origin);
        tokio::spawn(serve_connection(stream, cache, app_origin));
    }
}

/// Serves requests on one connection until the client closes it, asks to
/// close, goes idle, or sends something we cannot parse.
async fn serve_connection(
    mut stream: TcpStream,
    cache: Arc<ImageCache>,
    app_origin: Arc<Option<String>>,
) {
    let mut pending: Vec<u8> = Vec::with_capacity(2048);
    loop {
        let head = match tokio::time::timeout(IDLE, read_head(&mut stream, &mut pending)).await {
            Ok(Ok(Some(head))) => head,
            Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
        };
        let request = parse_head(&head);
        let keep_alive = request.as_ref().is_some_and(|r| r.keep_alive);
        let origin = request.as_ref().and_then(|r| r.origin.clone());
        let (status, mime, body) = match request.and_then(|r| r.filename) {
            Some(name) => match read_image(&cache, &name).await {
                Some((mime, data)) => ("200 OK", mime, data),
                None => ("404 Not Found", "text/plain", Vec::new()),
            },
            None => ("400 Bad Request", "text/plain", Vec::new()),
        };
        // Access-Control-Allow-Origin lets the app read the pixels of these
        // images in a canvas (the icon check); without it the canvas is
        // tainted. Only the app's own origin gets it, so a web page in a
        // browser cannot read what HexDesk has cached.
        let allow_origin = match (origin, app_origin.as_deref()) {
            (Some(origin), Some(app)) if origin == app => {
                format!("Access-Control-Allow-Origin: {origin}\r\n")
            }
            _ => String::new(),
        };
        let header = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: public, max-age=86400\r\nX-Content-Type-Options: nosniff\r\n{allow_origin}Vary: Origin\r\nConnection: {}\r\n\r\n",
            body.len(),
            if keep_alive { "keep-alive" } else { "close" },
        );
        if stream.write_all(header.as_bytes()).await.is_err()
            || stream.write_all(&body).await.is_err()
        {
            return;
        }
        if !keep_alive {
            break;
        }
    }
    // A graceful close (FIN) instead of a reset.
    let _ = stream.shutdown().await;
}

/// Reads until a full request head ("\r\n\r\n") is buffered and returns it;
/// bytes after it stay in `pending` for the next request. None on a clean
/// close before any bytes; an error on a too-long head or a broken socket.
async fn read_head<R: tokio::io::AsyncRead + Unpin>(
    stream: &mut R,
    pending: &mut Vec<u8>,
) -> std::io::Result<Option<Vec<u8>>> {
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(end) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = pending.split_off(end + 4);
            let head = std::mem::replace(pending, rest);
            return Ok(Some(head));
        }
        if pending.len() > MAX_HEAD {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "request head too long",
            ));
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return if pending.is_empty() {
                Ok(None)
            } else {
                Err(std::io::ErrorKind::UnexpectedEof.into())
            };
        }
        pending.extend_from_slice(&chunk[..n]);
    }
}

/// A cached image and its type by its own bytes, or `None` when the file is
/// missing or is not a PNG, JPEG or WebP.
async fn read_image(cache: &ImageCache, name: &str) -> Option<(&'static str, Vec<u8>)> {
    let data = tokio::fs::read(cache.path_of(name)?).await.ok()?;
    Some((image_type(&data)?, data))
}

struct ImageRequest {
    /// The requested file, or None when the path is not a plain image name.
    filename: Option<String>,
    keep_alive: bool,
    /// The page that asked, from the `Origin` header.
    origin: Option<String>,
}

/// Parses "GET /name HTTP/1.x" plus a Connection header. HTTP/1.1 keeps the
/// connection open unless it says close; HTTP/1.0 only with keep-alive.
fn parse_head(head: &[u8]) -> Option<ImageRequest> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.split("\r\n");
    let mut parts = lines.next()?.split_whitespace();
    let (method, path, version) = (parts.next()?, parts.next()?, parts.next()?);
    let headers: Vec<(&str, &str)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    let header = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    };
    let connection = header("connection").map(str::to_ascii_lowercase);
    let keep_alive = match connection.as_deref() {
        Some(v) if v.contains("close") => false,
        Some(v) if v.contains("keep-alive") => true,
        _ => version == "HTTP/1.1",
    };
    let name = path.strip_prefix('/').unwrap_or("");
    let safe = method == "GET" && is_plain_name(name);
    Some(ImageRequest {
        filename: safe.then(|| name.to_string()),
        keep_alive,
        origin: header("origin").map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    /// The origin the app's pages load from in these tests.
    const APP: &str = "http://tauri.localhost";

    /// A request head the size Chromium sends for an image (well over 512 bytes).
    fn browser_request(name: &str, connection: &str) -> String {
        request_from(name, connection, APP)
    }

    fn request_from(name: &str, connection: &str, origin: &str) -> String {
        let filler = "x".repeat(600);
        format!(
            "GET /{name} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nUser-Agent: Mozilla/5.0 {filler}\r\nAccept: image/avif,image/webp,*/*\r\nConnection: {connection}\r\n\r\n"
        )
    }

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(3, 2)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    /// Reads one response: the head, then exactly Content-Length body bytes.
    async fn read_response(stream: &mut TcpStream) -> (String, Vec<u8>) {
        let mut pending = Vec::new();
        let head = read_head(stream, &mut pending).await.unwrap().unwrap();
        let head = String::from_utf8(head).unwrap();
        let len: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("Content-Length: "))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        while pending.len() < len {
            let mut chunk = [0u8; 4096];
            let n = stream.read(&mut chunk).await.unwrap();
            assert!(n > 0, "connection closed mid-body");
            pending.extend_from_slice(&chunk[..n]);
        }
        (head, pending)
    }

    async fn start_server(dir: &std::path::Path) -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(serve(listener, ImageCache::new(dir), Some(APP.to_string())));
        addr
    }

    fn temp_dir_with(files: &[(&str, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ff-img-test-{}-{}",
            std::process::id(),
            rand_suffix()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, data) in files {
            std::fs::write(dir.join(name), data).unwrap();
        }
        dir
    }

    fn rand_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    #[test]
    fn serves_several_long_requests_on_one_connection() {
        let png = encoded(image::ImageFormat::Png);
        let jpeg = encoded(image::ImageFormat::Jpeg);
        let dir = temp_dir_with(&[("a.png", &png), ("b.jpg", &jpeg)]);
        runtime().block_on(async {
            let addr = start_server(&dir).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            for (name, body, mime) in [
                ("a.png", &png[..], "image/png"),
                ("b.jpg", &jpeg[..], "image/jpeg"),
                ("a.png", &png[..], "image/png"),
            ] {
                stream
                    .write_all(browser_request(name, "keep-alive").as_bytes())
                    .await
                    .unwrap();
                let (head, got) = read_response(&mut stream).await;
                assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
                assert!(head.contains(&format!("Content-Type: {mime}")), "{head}");
                assert!(head.contains("Connection: keep-alive"), "{head}");
                assert!(head.contains("X-Content-Type-Options: nosniff"), "{head}");
                // The icon check reads pixels of these images in a canvas.
                assert!(
                    head.contains(&format!("Access-Control-Allow-Origin: {APP}")),
                    "{head}"
                );
                assert_eq!(got, body);
            }
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn answers_pipelined_requests_in_order() {
        let a = encoded(image::ImageFormat::Png);
        let b = encoded(image::ImageFormat::Jpeg);
        let dir = temp_dir_with(&[("a.png", &a), ("b.png", &b)]);
        runtime().block_on(async {
            let addr = start_server(&dir).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let both = format!(
                "{}{}",
                browser_request("a.png", "keep-alive"),
                browser_request("b.png", "keep-alive")
            );
            stream.write_all(both.as_bytes()).await.unwrap();
            assert_eq!(read_response(&mut stream).await.1, a);
            // The type comes from the file's bytes, not from its name.
            let (head, body) = read_response(&mut stream).await;
            assert!(head.contains("Content-Type: image/jpeg"), "{head}");
            assert_eq!(body, b);
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn closes_cleanly_when_asked_and_reports_missing_files() {
        let dir = temp_dir_with(&[]);
        runtime().block_on(async {
            let addr = start_server(&dir).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream
                .write_all(browser_request("missing.png", "close").as_bytes())
                .await
                .unwrap();
            let (head, body) = read_response(&mut stream).await;
            assert!(head.starts_with("HTTP/1.1 404 Not Found"), "{head}");
            assert!(head.contains("Connection: close"), "{head}");
            assert!(body.is_empty());
            // A graceful close: the next read sees end of stream, not a reset.
            let mut rest = [0u8; 16];
            assert_eq!(stream.read(&mut rest).await.unwrap(), 0);
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_origin_cannot_read_the_pixels() {
        let png = encoded(image::ImageFormat::Png);
        let dir = temp_dir_with(&[("a.png", &png)]);
        runtime().block_on(async {
            let addr = start_server(&dir).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream
                .write_all(request_from("a.png", "close", "https://evil.example").as_bytes())
                .await
                .unwrap();
            let (head, body) = read_response(&mut stream).await;
            assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
            assert!(!head.contains("Access-Control-Allow-Origin"), "{head}");
            assert!(head.contains("Vary: Origin"), "{head}");
            assert_eq!(body, png);
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cached_file_that_is_not_an_image_is_not_served() {
        let dir = temp_dir_with(&[("page.png", b"<!DOCTYPE html><script>x</script>")]);
        runtime().block_on(async {
            let addr = start_server(&dir).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream
                .write_all(browser_request("page.png", "close").as_bytes())
                .await
                .unwrap();
            let (head, body) = read_response(&mut stream).await;
            assert!(head.starts_with("HTTP/1.1 404 Not Found"), "{head}");
            assert!(body.is_empty());
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_requests_and_refuses_paths() {
        let ok = parse_head(b"GET /a.png HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(ok.filename.as_deref(), Some("a.png"));
        assert!(ok.keep_alive);
        assert!(
            !parse_head(b"GET /a.png HTTP/1.0\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        assert!(
            parse_head(b"GET /a.png HTTP/1.0\r\nconnection: Keep-Alive\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        assert!(
            !parse_head(b"GET /a.png HTTP/1.1\r\nConnection: close\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        for bad in [
            &b"GET /../secret HTTP/1.1\r\n\r\n"[..],
            b"GET /dir/a.png HTTP/1.1\r\n\r\n",
            b"GET /a\\b HTTP/1.1\r\n\r\n",
            b"POST /a.png HTTP/1.1\r\n\r\n",
            b"GET / HTTP/1.1\r\n\r\n",
            b"GET /CON.png HTTP/1.1\r\n\r\n",
            b"GET /a.png:stream HTTP/1.1\r\n\r\n",
            b"GET /secret.txt HTTP/1.1\r\n\r\n",
        ] {
            assert!(
                parse_head(bad).unwrap().filename.is_none(),
                "{:?}",
                std::str::from_utf8(bad)
            );
        }
        assert!(parse_head(b"nonsense").is_none());
    }
}

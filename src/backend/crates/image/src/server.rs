//! The local HTTP server that hands item icons to the frontend.
//!
//! It is a minimal HTTP/1.1 server: `GET /icon/{uniqueName}` answers with the
//! item's icon, with keep-alive so one browser connection serves many
//! icons. An icon HexDesk ships is served as it is; otherwise the [`Icons`]
//! it is given say where an icon may come from, and the first source that
//! has a whole, non-blank image wins. An icon that is not
//! cached yet is downloaded then, so only icons the app shows are ever
//! downloaded. With `?ink=rrggbb` a glyph (see [`crate::is_glyph`]) comes
//! back drawn in that colour, so it shows on the page asking for it. It
//! answers with the type the image's own bytes give, and lets only the app's
//! own origin read the pixels.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, warn};

use crate::cache::ImageCache;
use crate::check::{image_type, is_blank};
use crate::glyph::{is_glyph, parse_ink, recolour};
use crate::schema::Source;

/// Longest request head we accept; image requests are well under 2 KB.
const MAX_HEAD: usize = 16 * 1024;
/// A browser keeps idle connections around; close ours after this long.
const IDLE: Duration = Duration::from_secs(15);
/// The longest `uniqueName` asked for.
const MAX_UNIQUE_NAME: usize = 512;
/// Downloads that run at the same time, so a screen full of new icons does
/// not open dozens of connections to one source.
const PARALLEL: usize = 8;
/// How long a source that failed is skipped before it is tried again.
const RETRY_FAILED: Duration = Duration::from_secs(10 * 60);
/// How long a source whose image is blank is skipped. The image only changes
/// with a game update, which also changes the export's file.
const RETRY_BLANK: Duration = Duration::from_secs(24 * 60 * 60);

/// Where item icons come from, for [`serve`].
pub trait Icons: Send + Sync + 'static {
    /// The sources of the icon of the item `unique_name`, best first; empty
    /// for an item that is not in the catalogue.
    fn sources(&self, unique_name: &str) -> Vec<Source>;

    /// Downloads the image of one source. Blocking.
    fn fetch(&self, source: &Source) -> Result<Vec<u8>, String>;
}

/// An icon's key and the ink it was drawn in.
type InkedKey = (String, [u8; 3]);

/// What the server shares between connections.
struct Shared {
    cache: ImageCache,
    icons: Arc<dyn Icons>,
    app_origin: Option<String>,
    /// Cache names whose source failed or was blank, until when to skip them.
    skipped: Mutex<HashMap<String, Instant>>,
    downloads: Gate,
    /// Whether each icon served so far is a glyph, by its key.
    glyphs: Mutex<HashMap<String, bool>>,
    /// Glyphs drawn in an ink, by key and ink.
    inked: Mutex<HashMap<InkedKey, Vec<u8>>>,
}

/// Serves item icons on `listener` until it fails, one task per
/// connection, forever. A request whose `Origin` is `app_origin` may read
/// the image's pixels.
///
/// It reads each request up to the blank line after the headers. Reading only
/// a fixed number of bytes and closing the socket after one response does not
/// work: Chromium's image requests are often longer, and closing a socket with
/// unread data makes Windows send a reset (ERR_CONNECTION_RESET).
pub async fn serve(
    listener: TcpListener,
    cache: ImageCache,
    icons: Arc<dyn Icons>,
    app_origin: Option<String>,
) {
    let shared = Arc::new(Shared {
        cache,
        icons,
        app_origin,
        skipped: Mutex::new(HashMap::new()),
        downloads: Gate::new(PARALLEL),
        glyphs: Mutex::new(HashMap::new()),
        inked: Mutex::new(HashMap::new()),
    });
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        tokio::spawn(serve_connection(stream, Arc::clone(&shared)));
    }
}

/// Serves requests on one connection until the client closes it, asks to
/// close, goes idle, or sends something we cannot parse.
async fn serve_connection(mut stream: TcpStream, shared: Arc<Shared>) {
    let mut pending: Vec<u8> = Vec::with_capacity(2048);
    loop {
        let head = match tokio::time::timeout(IDLE, read_head(&mut stream, &mut pending)).await {
            Ok(Ok(Some(head))) => head,
            Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
        };
        let request = parse_head(&head);
        let keep_alive = request.as_ref().is_some_and(|r| r.keep_alive);
        let origin = request.as_ref().and_then(|r| r.origin.clone());
        let ink = request.as_ref().and_then(|r| r.ink);
        let found = match request.and_then(|r| r.item) {
            Some(unique_name) => match icon(&shared, &unique_name).await {
                Some((key, data)) => match ink {
                    Some(ink) => in_ink(&shared, key, data, ink).await,
                    None => Some(data),
                },
                None => None,
            }
            .ok_or("404 Not Found"),
            None => Err("400 Bad Request"),
        };
        let (status, mime, body) = match found {
            Ok(data) => match image_type(&data) {
                Some(mime) => ("200 OK", mime, data),
                None => ("404 Not Found", "text/plain", Vec::new()),
            },
            Err(status) => (status, "text/plain", Vec::new()),
        };
        // Access-Control-Allow-Origin lets the app read the pixels of these
        // images in a canvas (the icon check); without it the canvas is
        // tainted. Only the app's own origin gets it, so a web page in a
        // browser cannot read what HexDesk has cached.
        let allow_origin = match (origin, shared.app_origin.as_deref()) {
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

/// The icon of `unique_name` and a key for it: a bundled icon, or the first
/// source that has one, from the cache or downloaded, checked and cached now.
/// `None` when no source has a whole, non-blank image.
async fn icon(shared: &Arc<Shared>, unique_name: &str) -> Option<(String, Vec<u8>)> {
    if let Some(bytes) = crate::schema::bundled(unique_name) {
        return Some((format!("bundled:{unique_name}"), bytes.to_vec()));
    }
    for source in shared.icons.sources(unique_name) {
        let name = source.cache_name();
        if let Some((_, found)) = read_image(&shared.cache, &name).await {
            return Some((name, found));
        }
        if shared.is_skipped(&name) {
            continue;
        }
        let worker = Arc::clone(shared);
        let downloaded = tokio::task::spawn_blocking(move || {
            let _slot = worker.downloads.enter();
            download(&worker, &source)
        })
        .await
        .unwrap_or(Err(Miss::Failed));
        match downloaded {
            Ok(bytes) => return Some((name, bytes)),
            Err(Miss::Blank) => shared.skip(&name, RETRY_BLANK),
            Err(Miss::Failed) => shared.skip(&name, RETRY_FAILED),
        }
    }
    None
}

/// The icon `key` drawn in `ink` when it is a glyph, otherwise as it is. Each
/// icon is judged once, and each glyph drawn once per ink. `None` only when
/// the work could not finish.
async fn in_ink(
    shared: &Arc<Shared>,
    key: String,
    bytes: Vec<u8>,
    ink: [u8; 3],
) -> Option<Vec<u8>> {
    if let Some(done) = shared
        .inked
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(key.clone(), ink))
    {
        return Some(done.clone());
    }
    let known = shared
        .glyphs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .copied();
    if known == Some(false) {
        return Some(bytes);
    }
    let worker = Arc::clone(shared);
    tokio::task::spawn_blocking(move || {
        let glyph = known.unwrap_or_else(|| is_glyph(&bytes).unwrap_or(false));
        worker
            .glyphs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.clone(), glyph);
        if !glyph {
            return bytes;
        }
        match recolour(&bytes, ink) {
            Ok(inked) => {
                worker
                    .inked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert((key, ink), inked.clone());
                inked
            }
            Err(error) => {
                warn!(icon = %key, error = %error, "glyph could not be drawn in the page's colour");
                bytes
            }
        }
    })
    .await
    .ok()
}

/// Why a source gave no icon.
enum Miss {
    /// Its image shows nothing: transparent, or a white square.
    Blank,
    /// It could not be downloaded, or sent something that is not its image.
    Failed,
}

/// Downloads one source's image, checks it and caches it.
fn download(shared: &Shared, source: &Source) -> Result<Vec<u8>, Miss> {
    let url = source.url();
    let bytes = shared.icons.fetch(source).map_err(|error| {
        debug!(url = %url, error = %error, "item icon was not downloaded");
        Miss::Failed
    })?;
    if !source.verifies(&bytes) {
        warn!(url = %url, "item icon does not match the hash the export names");
        return Err(Miss::Failed);
    }
    match is_blank(&bytes) {
        Ok(false) => {}
        Ok(true) => {
            debug!(url = %url, "item icon is blank");
            return Err(Miss::Blank);
        }
        Err(reason) => {
            warn!(url = %url, reason = %reason, "item icon was refused");
            return Err(Miss::Failed);
        }
    }
    if let Err(error) = shared.cache.store(&source.cache_name(), &bytes) {
        // Served anyway; the next request downloads it again.
        warn!(url = %url, error = %error, "item icon was not cached");
    }
    Ok(bytes)
}

impl Shared {
    fn is_skipped(&self, name: &str) -> bool {
        let mut skipped = self.skipped.lock().unwrap_or_else(|e| e.into_inner());
        match skipped.get(name) {
            Some(until) if Instant::now() < *until => true,
            Some(_) => {
                skipped.remove(name);
                false
            }
            None => false,
        }
    }

    fn skip(&self, name: &str, wait: Duration) {
        self.skipped
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name.to_string(), Instant::now() + wait);
    }
}

/// Lets at most a fixed number of blocking downloads run at once.
struct Gate {
    open: Mutex<usize>,
    freed: Condvar,
}

/// A place in the [`Gate`], given back when dropped.
struct Slot<'a>(&'a Gate);

impl Gate {
    fn new(places: usize) -> Gate {
        Gate {
            open: Mutex::new(places),
            freed: Condvar::new(),
        }
    }

    /// Waits for a free place.
    fn enter(&self) -> Slot<'_> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        while *open == 0 {
            open = self.freed.wait(open).unwrap_or_else(|e| e.into_inner());
        }
        *open -= 1;
        Slot(self)
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.0.open.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.0.freed.notify_one();
    }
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

struct IconRequest {
    /// The item whose icon is asked for, or None when the path does not name
    /// one.
    item: Option<String>,
    /// The colour to draw a glyph in, from `?ink=rrggbb`.
    ink: Option<[u8; 3]>,
    keep_alive: bool,
    /// The page that asked, from the `Origin` header.
    origin: Option<String>,
}

/// `path` without the `/v{number}` it may start with. The app raises the
/// number when the cache is cleared, so the browser asks for every icon again
/// instead of showing the one it remembers.
fn without_version(path: &str) -> &str {
    path.strip_prefix("/v")
        .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(path)
}

/// Parses "GET [/v{number}]/icon/{uniqueName}[?ink=rrggbb] HTTP/1.x" plus a
/// Connection header.
/// HTTP/1.1 keeps the connection open unless it says close; HTTP/1.0 only
/// with keep-alive.
fn parse_head(head: &[u8]) -> Option<IconRequest> {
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
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let item = without_version(path)
        .strip_prefix("/icon")
        .filter(|name| method == "GET" && is_unique_name(name));
    let ink = query.strip_prefix("ink=").and_then(parse_ink);
    Some(IconRequest {
        item: item.map(str::to_string),
        ink,
        keep_alive,
        origin: header("origin").map(str::to_string),
    })
}

/// A path-like item name as the catalogue writes it: segments of letters,
/// digits and `_` after a `/`. Anything else, such as a query or an escape,
/// names no item.
fn is_unique_name(name: &str) -> bool {
    name.len() <= MAX_UNIQUE_NAME
        && name.strip_prefix('/').is_some_and(|rest| {
            rest.split('/').all(|segment| {
                !segment.is_empty()
                    && segment
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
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

    /// Items with WFCD sources only, and what each image URL answers.
    #[derive(Default)]
    struct FakeIcons {
        items: HashMap<String, Vec<&'static str>>,
        answers: HashMap<String, Result<Vec<u8>, String>>,
        fetched: Mutex<Vec<String>>,
    }

    impl FakeIcons {
        fn item(mut self, unique_name: &str, images: &[&'static str]) -> Self {
            self.items.insert(unique_name.into(), images.to_vec());
            self
        }

        fn answer(mut self, image: &str, answer: Result<Vec<u8>, String>) -> Self {
            self.answers.insert(crate::source::url(image), answer);
            self
        }

        fn fetched(&self) -> Vec<String> {
            self.fetched.lock().unwrap().clone()
        }
    }

    impl Icons for FakeIcons {
        fn sources(&self, unique_name: &str) -> Vec<Source> {
            self.items
                .get(unique_name)
                .into_iter()
                .flatten()
                .map(|name| Source::Wfcd((*name).into()))
                .collect()
        }

        fn fetch(&self, source: &Source) -> Result<Vec<u8>, String> {
            let url = source.url();
            self.fetched.lock().unwrap().push(url.clone());
            self.answers
                .get(&url)
                .cloned()
                .unwrap_or_else(|| Err("HTTP 404".into()))
        }
    }

    /// A request head the size Chromium sends for an image (well over 512 bytes).
    fn browser_request(item: &str, connection: &str) -> String {
        request_from(item, connection, APP)
    }

    fn request_from(item: &str, connection: &str, origin: &str) -> String {
        let filler = "x".repeat(600);
        format!(
            "GET /icon{item} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nUser-Agent: Mozilla/5.0 {filler}\r\nAccept: image/avif,image/webp,*/*\r\nConnection: {connection}\r\n\r\n"
        )
    }

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(3, 2)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    fn white_square() -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 255, 255, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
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

    async fn ask(addr: std::net::SocketAddr, request: &str) -> (String, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        read_response(&mut stream).await
    }

    async fn start_server(dir: &std::path::Path, icons: Arc<FakeIcons>) -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(serve(
            listener,
            ImageCache::new(dir),
            icons,
            Some(APP.to_string()),
        ));
        addr
    }

    fn temp_dir_with(files: &[(&str, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hexdesk-img-test-{}-{}",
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
    fn serves_several_cached_icons_on_one_connection() {
        let png = encoded(image::ImageFormat::Png);
        let jpeg = encoded(image::ImageFormat::Jpeg);
        let dir = temp_dir_with(&[("a.png", &png), ("b.jpg", &jpeg)]);
        let icons = Arc::new(
            FakeIcons::default()
                .item("/Lotus/A", &["a.png"])
                .item("/Lotus/B", &["b.jpg"]),
        );
        runtime().block_on(async {
            let addr = start_server(&dir, Arc::clone(&icons)).await;
            let mut stream = TcpStream::connect(addr).await.unwrap();
            for (item, body, mime) in [
                ("/Lotus/A", &png[..], "image/png"),
                ("/Lotus/B", &jpeg[..], "image/jpeg"),
                ("/Lotus/A", &png[..], "image/png"),
            ] {
                stream
                    .write_all(browser_request(item, "keep-alive").as_bytes())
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
        assert!(icons.fetched().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_icon_is_downloaded_once_and_cached() {
        let png = encoded(image::ImageFormat::Png);
        let dir = temp_dir_with(&[]);
        let icons = Arc::new(
            FakeIcons::default()
                .item("/Lotus/A", &["a.png"])
                .answer("a.png", Ok(png.clone())),
        );
        runtime().block_on(async {
            let addr = start_server(&dir, Arc::clone(&icons)).await;
            for _ in 0..2 {
                let (head, body) = ask(addr, &browser_request("/Lotus/A", "close")).await;
                assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
                assert_eq!(body, png);
            }
        });
        assert_eq!(icons.fetched().len(), 1);
        assert_eq!(std::fs::read(dir.join("a.png")).unwrap(), png);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_blank_or_failing_source_gives_way_to_the_next_and_is_not_asked_again() {
        let png = encoded(image::ImageFormat::Png);
        let dir = temp_dir_with(&[]);
        let icons = Arc::new(
            FakeIcons::default()
                .item(
                    "/Lotus/A",
                    &["blank.png", "broken.png", "page.png", "good.png"],
                )
                .answer("blank.png", Ok(white_square()))
                .answer("broken.png", Err("timed out".into()))
                .answer("page.png", Ok(b"<!DOCTYPE html>".to_vec()))
                .answer("good.png", Ok(png.clone())),
        );
        runtime().block_on(async {
            let addr = start_server(&dir, Arc::clone(&icons)).await;
            let (head, body) = ask(addr, &browser_request("/Lotus/A", "close")).await;
            assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
            assert_eq!(body, png);
            // The first request tries each source once, in order.
            assert_eq!(icons.fetched().len(), 4);
            ask(addr, &browser_request("/Lotus/A", "close")).await;
        });
        // The second request does not ask the sources that gave nothing again.
        // The source that worked is downloaded again when its cache file
        // cannot be read or written, which the server treats as a miss.
        let fetched = icons.fetched();
        for name in ["blank.png", "broken.png", "page.png"] {
            assert_eq!(
                fetched.iter().filter(|url| url.ends_with(name)).count(),
                1,
                "{name} in {fetched:?}"
            );
        }
        assert!(
            fetched.iter().any(|url| url.ends_with("good.png")),
            "{fetched:?}"
        );
        for name in ["blank.png", "broken.png", "page.png"] {
            assert!(!dir.join(name).exists(), "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_item_without_an_image_is_not_found() {
        let dir = temp_dir_with(&[]);
        let icons = Arc::new(
            FakeIcons::default()
                .item("/Lotus/Blank", &["blank.png"])
                .answer("blank.png", Ok(white_square())),
        );
        runtime().block_on(async {
            let addr = start_server(&dir, Arc::clone(&icons)).await;
            for item in ["/Lotus/Unknown", "/Lotus/Blank"] {
                let mut stream = TcpStream::connect(addr).await.unwrap();
                stream
                    .write_all(browser_request(item, "close").as_bytes())
                    .await
                    .unwrap();
                let (head, body) = read_response(&mut stream).await;
                assert!(head.starts_with("HTTP/1.1 404 Not Found"), "{head}");
                assert!(head.contains("Connection: close"), "{head}");
                assert!(body.is_empty());
                // A graceful close: the next read sees end of stream, not a reset.
                let mut rest = [0u8; 16];
                assert_eq!(stream.read(&mut rest).await.unwrap(), 0);
            }
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bundled_icon_is_served_without_any_source() {
        let dir = temp_dir_with(&[]);
        let icons = Arc::new(FakeIcons::default());
        runtime().block_on(async {
            let addr = start_server(&dir, Arc::clone(&icons)).await;
            let (head, body) = ask(addr, &browser_request("/_currency/Platinum", "close")).await;
            assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
            assert!(head.contains("Content-Type: image/webp"), "{head}");
            assert_eq!(body, crate::schema::bundled("/_currency/Platinum").unwrap());
        });
        assert!(icons.fetched().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn white_cross() -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(16, 16, |x, y| {
            if x == 8 || y == 8 {
                image::Rgba([255, 255, 255, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            }
        })
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_glyph_comes_back_in_the_ink_asked_for_and_other_icons_as_they_are() {
        let glyph = white_cross();
        let photo = encoded(image::ImageFormat::Png);
        let dir = temp_dir_with(&[("glyph.png", &glyph), ("photo.png", &photo)]);
        let icons = Arc::new(
            FakeIcons::default()
                .item("/Lotus/Sigil", &["glyph.png"])
                .item("/Lotus/Photo", &["photo.png"]),
        );
        runtime().block_on(async {
            let addr = start_server(&dir, icons).await;
            // Twice: the second answer comes from memory.
            for _ in 0..2 {
                let (head, body) =
                    ask(addr, &browser_request("/Lotus/Sigil?ink=1f2328", "close")).await;
                assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
                assert!(head.contains("Content-Type: image/png"), "{head}");
                let image = image::load_from_memory(&body).unwrap().to_rgba8();
                assert_eq!(image.get_pixel(8, 2).0, [0x1f, 0x23, 0x28, 255]);
            }
            let (_, plain) = ask(addr, &browser_request("/Lotus/Sigil", "close")).await;
            assert_eq!(plain, glyph);
            let (_, body) = ask(addr, &browser_request("/Lotus/Photo?ink=1f2328", "close")).await;
            assert_eq!(body, photo);
        });
        // The cached file stays as the source sent it.
        assert_eq!(std::fs::read(dir.join("glyph.png")).unwrap(), glyph);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn another_origin_cannot_read_the_pixels() {
        let png = encoded(image::ImageFormat::Png);
        let dir = temp_dir_with(&[("a.png", &png)]);
        let icons = Arc::new(FakeIcons::default().item("/Lotus/A", &["a.png"]));
        runtime().block_on(async {
            let addr = start_server(&dir, icons).await;
            let request = request_from("/Lotus/A", "close", "https://evil.example");
            let (head, body) = ask(addr, &request).await;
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
        let icons = Arc::new(FakeIcons::default().item("/Lotus/A", &["page.png"]));
        runtime().block_on(async {
            let addr = start_server(&dir, icons).await;
            let (head, body) = ask(addr, &browser_request("/Lotus/A", "close")).await;
            assert!(head.starts_with("HTTP/1.1 404 Not Found"), "{head}");
            assert!(body.is_empty());
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn at_most_a_few_downloads_run_at_once() {
        let gate = Arc::new(Gate::new(2));
        let running = Arc::new(Mutex::new((0usize, 0usize)));
        std::thread::scope(|scope| {
            for _ in 0..6 {
                let (gate, running) = (Arc::clone(&gate), Arc::clone(&running));
                scope.spawn(move || {
                    let _slot = gate.enter();
                    {
                        let mut r = running.lock().unwrap();
                        r.0 += 1;
                        r.1 = r.1.max(r.0);
                    }
                    std::thread::sleep(Duration::from_millis(20));
                    running.lock().unwrap().0 -= 1;
                });
            }
        });
        assert_eq!(running.lock().unwrap().1, 2);
    }

    #[test]
    fn parses_requests_and_refuses_paths() {
        let ok = parse_head(b"GET /icon/Lotus/Types/A_b1 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(ok.item.as_deref(), Some("/Lotus/Types/A_b1"));
        assert!(ok.keep_alive);
        let versioned = parse_head(b"GET /v12/icon/Lotus/A HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(versioned.item.as_deref(), Some("/Lotus/A"));
        assert_eq!(
            parse_head(b"GET /icon/_currency/Endo HTTP/1.1\r\n\r\n")
                .unwrap()
                .item
                .as_deref(),
            Some("/_currency/Endo")
        );
        assert!(
            !parse_head(b"GET /icon/Lotus/A HTTP/1.0\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        assert!(
            parse_head(b"GET /icon/Lotus/A HTTP/1.0\r\nconnection: Keep-Alive\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        assert!(
            !parse_head(b"GET /icon/Lotus/A HTTP/1.1\r\nConnection: close\r\n\r\n")
                .unwrap()
                .keep_alive
        );
        for bad in [
            &b"GET /icon/../secret HTTP/1.1\r\n\r\n"[..],
            b"GET /icon/Lotus//A HTTP/1.1\r\n\r\n",
            b"GET /icon/Lotus/A%2F HTTP/1.1\r\n\r\n",
            b"GET /icon/Lotus/A.png HTTP/1.1\r\n\r\n",
            b"GET /icon/ HTTP/1.1\r\n\r\n",
            b"GET /icon HTTP/1.1\r\n\r\n",
            b"GET /a.png HTTP/1.1\r\n\r\n",
            b"POST /icon/Lotus/A HTTP/1.1\r\n\r\n",
        ] {
            assert!(
                parse_head(bad).unwrap().item.is_none(),
                "{:?}",
                std::str::from_utf8(bad)
            );
        }
        // A query never names an item; only `ink` is read from it.
        let inked = parse_head(b"GET /icon/Lotus/A?ink=1f2328 HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(inked.item.as_deref(), Some("/Lotus/A"));
        assert_eq!(inked.ink, Some([0x1f, 0x23, 0x28]));
        let other = parse_head(b"GET /icon/Lotus/A?x=1 HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(other.item.as_deref(), Some("/Lotus/A"));
        assert_eq!(other.ink, None);
        let named = parse_head(b"GET /icon/Lotus/A?ink=red HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(named.ink, None);
        let long = format!("GET /icon/{} HTTP/1.1\r\n\r\n", "A".repeat(MAX_UNIQUE_NAME));
        assert!(parse_head(long.as_bytes()).unwrap().item.is_none());
        assert!(parse_head(b"nonsense").is_none());
    }
}

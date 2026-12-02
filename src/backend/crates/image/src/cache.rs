//! The on-disk image cache and the background download that fills it.
//!
//! One folder holds one file per item image, named exactly as the catalogue
//! names it. Only bytes that pass [`crate::check`] are stored, and only
//! missing images are downloaded, so a bad download never replaces a good
//! file. Downloads run in plain threads because the HTTP client is blocking;
//! the caller decides when to start them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hexdesk_net::Client;
use tracing::{debug, warn};

use crate::check::check;
use crate::source::{is_plain_name, url};

/// Images are small; a download that takes longer than this has stalled.
const TIMEOUT: Duration = Duration::from_secs(10);
/// Downloads that run at the same time.
const PARALLEL: usize = 8;

/// One folder with one file per item image.
pub struct ImageCache {
    dir: PathBuf,
}

impl ImageCache {
    /// A cache in `dir`; the folder is not created here.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The folder the images are stored in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether the image `name` is already cached.
    pub fn has(&self, name: &str) -> bool {
        self.path_of(name).is_some_and(|path| path.is_file())
    }

    /// Writes `bytes` as the image `name`, replacing any stored copy. A name
    /// that is not a plain file name, or bytes that are not a whole image,
    /// are refused, so nothing but an image lands in the cache folder.
    pub fn store(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self
            .path_of(name)
            .ok_or_else(|| format!("{name:?} is not a plain image name"))?;
        check(bytes).map_err(|reason| format!("{name} is not cached: {reason}"))?;
        hexdesk_persist::atomic_write(&path, bytes)
            .map_err(|error| format!("{name} could not be cached: {error}"))
    }

    /// Where the image `name` is stored: a file directly in the cache
    /// folder, or `None` for a name that is not plain.
    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        let path = self.dir.join(name);
        (is_plain_name(name) && path.parent() == Some(self.dir.as_path())).then_some(path)
    }

    /// The plain names among `names` that are not cached yet, without
    /// duplicates and in the order they first appear.
    pub fn missing<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut seen = HashSet::new();
        names
            .into_iter()
            .filter(|name| is_plain_name(name) && !self.has(name))
            .filter(|name| seen.insert(*name))
            .map(str::to_string)
            .collect()
    }
}

/// Downloads every image in `names` that the cache does not hold yet and
/// returns how many were stored. A failed download is logged and skipped; a
/// later prewarm tries again.
pub fn prewarm(cache: &ImageCache, client: &Client, names: &[String]) -> usize {
    let missing = cache.missing(names.iter().map(String::as_str));
    if missing.is_empty() {
        return 0;
    }
    debug!(count = missing.len(), "downloading item images");
    let mut stored = 0;
    for chunk in missing.chunks(PARALLEL) {
        stored += std::thread::scope(|scope| {
            let workers: Vec<_> = chunk
                .iter()
                .map(|name| scope.spawn(move || store_one(cache, client, name)))
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap_or(false))
                .filter(|stored| *stored)
                .count()
        });
    }
    debug!(count = stored, "item image prewarm finished");
    stored
}

/// Downloads and caches one image; `false` when either step failed. A
/// download that is not an image is logged as a warning: the source sent
/// something it should not have.
fn store_one(cache: &ImageCache, client: &Client, name: &str) -> bool {
    match fetch(client, name) {
        Ok(bytes) => match cache.store(name, &bytes) {
            Ok(()) => true,
            Err(error) => {
                warn!(image = name, error = %error, "item image was refused");
                false
            }
        },
        Err(error) => {
            debug!(error = %error, "item image was not downloaded");
            false
        }
    }
}

/// Fetches one image from the item-image CDN.
fn fetch(client: &Client, name: &str) -> Result<Vec<u8>, String> {
    let url = url(name);
    let options = hexdesk_net::Options {
        timeout: Some(TIMEOUT),
        ..hexdesk_net::Options::default()
    };
    let response = client
        .send_with(&hexdesk_net::Request::get(&url), &options)
        .map_err(|error| error.to_string())?;
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    // The CDN and GitHub send an image type; anything else, such as an error
    // page, is not an image whatever its file name says.
    if let Some(content_type) = response.header("content-type") {
        let content_type = content_type.to_ascii_lowercase();
        if !content_type.starts_with("image/")
            && !content_type.starts_with("application/octet-stream")
        {
            return Err(format!("{url}: sent {content_type}, not an image"));
        }
    }
    Ok(response.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hexdesk-image-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn png() -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(2, 2)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn stored_images_are_found_and_missing_names_are_listed_once() {
        let dir = temp_dir("store");
        let cache = ImageCache::new(&dir);
        assert!(!cache.has("A.png"));
        cache.store("A.png", &png()).unwrap();
        assert!(cache.has("A.png"));
        assert_eq!(std::fs::read(dir.join("A.png")).unwrap(), png());

        let missing = cache.missing(["A.png", "B.webp", "B.webp", "C.png"]);
        assert_eq!(missing, ["B.webp", "C.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names_that_could_leave_the_cache_are_ignored() {
        let dir = temp_dir("unsafe");
        let cache = ImageCache::new(&dir);
        assert!(!cache.has("../secret.png"));
        assert!(cache.store("../secret.png", &png()).is_err());
        assert!(!cache.has("dir/A.png"));
        assert!(cache.store("dir/A.png", &png()).is_err());
        assert!(cache.store("CON.png", &png()).is_err());
        assert!(cache.store("a.png:stream", &png()).is_err());
        assert!(cache.missing(["../secret.png", "dir/A.png"]).is_empty());
        assert!(!dir.join("..").join("secret.png").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bytes_that_are_not_an_image_never_replace_a_cached_one() {
        let dir = temp_dir("invalid");
        let cache = ImageCache::new(&dir);
        cache.store("A.png", &png()).unwrap();
        let error = cache.store("A.png", b"<!DOCTYPE html>").unwrap_err();
        assert!(error.contains("not cached"), "{error}");
        assert_eq!(std::fs::read(dir.join("A.png")).unwrap(), png());
        assert!(cache.store("B.png", b"not an image").is_err());
        assert!(!dir.join("B.png").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_name_list_downloads_nothing() {
        let dir = temp_dir("empty");
        let cache = ImageCache::new(&dir);
        let client = Client::new(hexdesk_net::Config::default());
        assert_eq!(prewarm(&cache, &client, &[]), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

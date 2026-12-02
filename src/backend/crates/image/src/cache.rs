//! The on-disk image cache and the background download that fills it.
//!
//! One folder holds one file per item image, named exactly as the catalogue
//! names it. Downloads run in plain threads because the HTTP client is
//! blocking; the caller decides when to start them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hexdesk_net::Client;
use tracing::debug;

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
        is_plain_name(name) && self.dir.join(name).is_file()
    }

    /// Writes `bytes` as the image `name`, replacing any stored copy. A name
    /// that is not a plain file name is refused, so it cannot leave the cache
    /// folder.
    pub fn store(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        if !is_plain_name(name) {
            return Err(format!("{name:?} is not a plain image name"));
        }
        hexdesk_persist::atomic_write(&self.dir.join(name), bytes)
            .map_err(|error| format!("{name} could not be cached: {error}"))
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

/// Downloads and caches one image; `false` when either step failed.
fn store_one(cache: &ImageCache, client: &Client, name: &str) -> bool {
    match fetch(client, name) {
        Ok(bytes) => match cache.store(name, &bytes) {
            Ok(()) => true,
            Err(error) => {
                debug!(error = %error, "item image was not cached");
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

    #[test]
    fn stored_images_are_found_and_missing_names_are_listed_once() {
        let dir = temp_dir("store");
        let cache = ImageCache::new(&dir);
        assert!(!cache.has("A.png"));
        cache.store("A.png", b"AAAA").unwrap();
        assert!(cache.has("A.png"));
        assert_eq!(std::fs::read(dir.join("A.png")).unwrap(), b"AAAA");

        let missing = cache.missing(["A.png", "B.webp", "B.webp", "C.png"]);
        assert_eq!(missing, ["B.webp", "C.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names_that_could_leave_the_cache_are_ignored() {
        let dir = temp_dir("unsafe");
        let cache = ImageCache::new(&dir);
        assert!(!cache.has("../secret.png"));
        assert!(cache.store("../secret.png", b"x").is_err());
        assert!(!cache.has("dir/A.png"));
        assert!(cache.store("dir/A.png", b"x").is_err());
        assert!(cache.missing(["../secret.png", "dir/A.png"]).is_empty());
        assert!(!dir.join("..").join("secret.png").exists());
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

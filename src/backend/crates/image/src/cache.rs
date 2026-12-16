//! The on-disk image cache and the download of one image.
//!
//! One folder holds one file per icon, named as its source names it (see
//! [`crate::schema::Source::cache_name`]). Only bytes that pass
//! [`crate::check`] are stored, so a bad download never replaces a good file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use hexdesk_net::Client;

use crate::check::check;
use crate::source::is_plain_name;

/// Images are small; a download that takes longer than this has stalled.
const TIMEOUT: Duration = Duration::from_secs(10);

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

    /// Removes every stored image. Each is downloaded again when it is asked
    /// for.
    pub fn clear(&self) -> Result<(), String> {
        for entry in std::fs::read_dir(&self.dir).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            std::fs::remove_file(&path)
                .map_err(|error| format!("{} could not be removed: {error}", path.display()))?;
        }
        Ok(())
    }

    /// Where the image `name` is stored: a file directly in the cache
    /// folder, or `None` for a name that is not plain.
    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        let path = self.dir.join(name);
        (is_plain_name(name) && path.parent() == Some(self.dir.as_path())).then_some(path)
    }
}

/// Downloads one image from `url`. Blocking.
pub fn download(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let options = hexdesk_net::Options {
        timeout: Some(TIMEOUT),
        ..hexdesk_net::Options::default()
    };
    let response = client
        .send_with(&hexdesk_net::Request::get(url), &options)
        .map_err(|error| error.to_string())?;
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    // The sources send an image type or none; anything else, such as an
    // error page, is not an image whatever its file name says.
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
    fn stored_images_are_found() {
        let dir = temp_dir("store");
        let cache = ImageCache::new(&dir);
        assert!(!cache.has("A.png"));
        cache.store("A.png", &png()).unwrap();
        assert!(cache.has("A.png"));
        assert_eq!(std::fs::read(dir.join("A.png")).unwrap(), png());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_cleared_cache_is_empty_and_can_be_filled_again() {
        let dir = temp_dir("clear");
        let cache = ImageCache::new(&dir);
        cache.store("A.png", &png()).unwrap();
        cache.clear().unwrap();
        assert!(!cache.has("A.png"));
        cache.store("A.png", &png()).unwrap();
        assert!(cache.has("A.png"));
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
}

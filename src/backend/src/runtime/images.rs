//! Item icons: the Public Export's image manifest, its stored copy and daily
//! refresh, and where the image server finds an item's icon. The same
//! refresh keeps the export's name tables in [`export_names`] current.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

use hexdesk_data::Source as CacheSource;
use hexdesk_diag::{info, warn};
use hexdesk_export::{parse_index, parse_manifest, ContentHash, Index, Manifest, MANIFEST};
use hexdesk_image::schema::{self, Source};
use tauri::{AppHandle, Manager};

use crate::app::clock;
use crate::app::state::AppState;
use crate::runtime::export_names;

/// The folder in the cache directory that holds the icons the app has shown.
pub(crate) const CACHE_DIR: &str = "icons";
/// A folder of item images that no part of the app reads. It can take
/// hundreds of megabytes, so it is removed at start.
const OLD_CACHE_DIR: &str = "img_cache";
/// The last valid image manifest, as the export served it.
const STORED_FILE: &str = "export_manifest.json";
/// The name its status is kept under, which the frontend reads.
const STATUS: &str = "image-manifest";

/// The published manifest and the hash it had in the export index.
struct Published {
    manifest: Arc<Manifest>,
    hash: ContentHash,
}

/// The published manifest. The image server reads it outside any command,
/// so it is not part of the app state.
static PUBLISHED: RwLock<Option<Published>> = RwLock::new(None);

fn manifest() -> Option<Arc<Manifest>> {
    PUBLISHED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|published| Arc::clone(&published.manifest))
}

fn published_hash() -> Option<ContentHash> {
    PUBLISHED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|published| published.hash)
}

fn publish(manifest: Manifest, hash: ContentHash) {
    *PUBLISHED.write().unwrap_or_else(|e| e.into_inner()) = Some(Published {
        manifest: Arc::new(manifest),
        hash,
    });
}

/// Publishes the manifest stored in `cache_dir`, so icons of the export are
/// found before the first refresh and offline. A stored copy that is not a
/// whole manifest is not used.
pub(crate) fn load_stored(cache_dir: &Path) {
    let Ok(bytes) = std::fs::read(cache_dir.join(STORED_FILE)) else {
        return;
    };
    let hash = ContentHash::of(&bytes);
    match parse_manifest(&bytes, &hash) {
        Ok((manifest, _)) => publish(manifest, hash),
        Err(e) => warn!(catalogue, error = %e, "The stored image manifest is not used"),
    }
}

/// Removes [`OLD_CACHE_DIR`] from `cache_dir` on a thread of its own, since
/// it can hold thousands of files. An icon that was in it is downloaded
/// again when it is shown.
pub(crate) fn remove_old_cache(cache_dir: &Path) {
    let old = cache_dir.join(OLD_CACHE_DIR);
    if !old.is_dir() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("remove-old-image-cache".into())
        .spawn(move || match std::fs::remove_dir_all(&old) {
            Ok(()) => info!(catalogue, path = %old.display(), "Old image cache removed"),
            Err(e) => {
                warn!(catalogue, path = %old.display(), error = %e, "Old image cache could not be removed")
            }
        });
    if let Err(e) = spawned {
        warn!(catalogue, error = %e, "Old image cache removal could not be started");
    }
}

fn get(request: &hexdesk_net::Request) -> Result<Vec<u8>, String> {
    let response = crate::app::net::client()
        .send(request)
        .map_err(|error| error.to_string())?;
    if !response.is_success() {
        return Err(format!("{}: HTTP {}", request.url, response.status));
    }
    Ok(response.body)
}

/// Daily: reads the export index and, when it names another manifest than
/// the published one, fetches, checks, stores and publishes that one. The
/// same index brings the export's name tables up to date. When anything
/// fails the published manifest and names stay.
pub(crate) fn refresh(app: &AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let index = fetch_index();
    refresh_names(&state, index.as_ref());
    let result = index.and_then(|index| update_manifest(&index));
    let report = |source, message| {
        state
            .cache
            .report(STATUS, source, message, clock::now_unix())
    };
    match result {
        Ok(()) => {
            report(CacheSource::Refreshed, None);
            Ok(())
        }
        Err(e) => {
            let source = if manifest().is_some() {
                CacheSource::Stale
            } else {
                CacheSource::Fallback
            };
            report(source, Some(format!("{STATUS}: the refresh failed: {e}")));
            Err(e)
        }
    }
}

fn fetch_index() -> Result<Index, String> {
    let packed = get(&hexdesk_export::api::index())?;
    parse_index(&packed).map_err(|e| {
        warn!(catalogue, source = STATUS, reason = %e, bytes = packed.len(), "Source body rejected");
        e.to_string()
    })
}

/// Brings the export's name tables in line with `index` and reports their
/// status. New node names reach the worldstate at once; new item names are
/// read by each command that shows them.
fn refresh_names(state: &AppState, index: Result<&Index, &String>) {
    let names = export_names::STATUS;
    let result = index.map_err(String::clone).and_then(|index| {
        let (nodes_changed, result) =
            export_names::update(index, &crate::app::paths::cache_dir(), &get);
        if nodes_changed {
            super::worldstate::republish_names(state);
        }
        result
    });
    match result {
        Ok(()) => state
            .cache
            .report(names, CacheSource::Refreshed, None, clock::now_unix()),
        Err(e) => {
            let source = if export_names::has_any() {
                CacheSource::Stale
            } else {
                CacheSource::Fallback
            };
            state.cache.report(
                names,
                source,
                Some(format!("{names}: the refresh failed: {e}")),
                clock::now_unix(),
            );
        }
    }
}

fn update_manifest(index: &Index) -> Result<(), String> {
    let file = index
        .file(MANIFEST)
        .expect("parse_index requires the manifest");
    if published_hash() == Some(file.hash) {
        return Ok(());
    }
    let bytes = get(&hexdesk_export::api::file(file))?;
    let (manifest, skipped) = parse_manifest(&bytes, &file.hash).map_err(|e| {
        warn!(catalogue, source = STATUS, reason = %e, bytes = bytes.len(), "Source body rejected");
        e.to_string()
    })?;
    match hexdesk_persist::atomic_write(&crate::app::paths::cache_dir().join(STORED_FILE), &bytes) {
        Ok(()) => super::provenance::record_stored(
            STATUS,
            &String::from_utf8_lossy(&bytes),
            Some(&file.hash.to_string()),
        ),
        Err(e) => warn!(catalogue, error = %e, "The image manifest could not be stored"),
    }
    info!(
        catalogue,
        icons = manifest.len(),
        skipped,
        "Image manifest refreshed"
    );
    publish(manifest, file.hash);
    Ok(())
}

/// Where the image server finds an item's icon: the schema in
/// `hexdesk-image`, fed with the current catalogue and manifest.
pub(crate) struct AppIcons {
    app: AppHandle,
    /// Each item's WFCD image name, built once per catalogue snapshot.
    images: Mutex<Option<ImageNames>>,
}

struct ImageNames {
    /// The snapshot the names were read from.
    catalogue: Arc<hexdesk_catalogue::Catalogue>,
    by_item: HashMap<String, Option<String>>,
}

impl AppIcons {
    pub(crate) fn new(app: AppHandle) -> AppIcons {
        AppIcons {
            app,
            images: Mutex::new(None),
        }
    }

    /// The item's WFCD image name, if the catalogue has one.
    fn image_name(&self, unique_name: &str) -> Option<String> {
        let catalogue = self.app.state::<AppState>().catalogue.current();
        let mut images = self.images.lock().unwrap_or_else(|e| e.into_inner());
        let stale = images
            .as_ref()
            .is_none_or(|names| !Arc::ptr_eq(&names.catalogue, &catalogue));
        if stale {
            // The list the screens show comes first: it has the currencies
            // and the names the screens use.
            let mut by_item = HashMap::new();
            for item in &catalogue.list {
                by_item
                    .entry(item.unique_name.clone())
                    .or_insert_with(|| item.image_name.clone());
            }
            for item in &catalogue.items {
                by_item
                    .entry(item.unique_name.clone())
                    .or_insert_with(|| item.image_name.clone());
            }
            *images = Some(ImageNames { catalogue, by_item });
        }
        images.as_ref()?.by_item.get(unique_name).cloned().flatten()
    }
}

impl hexdesk_image::Icons for AppIcons {
    /// Items the player owns but the catalogue lists under another path,
    /// such as inferred blueprints, still get their export icon.
    fn sources(&self, unique_name: &str) -> Vec<Source> {
        let image_name = self.image_name(unique_name);
        schema::sources(unique_name, image_name.as_deref(), manifest().as_deref())
    }

    fn fetch(&self, source: &Source) -> Result<Vec<u8>, String> {
        hexdesk_image::download(crate::app::net::client(), &source.url())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_image_cache_is_removed_and_the_new_one_kept() {
        let dir = std::env::temp_dir().join(format!("hexdesk-old-icons-{}", std::process::id()));
        let old = dir.join(OLD_CACHE_DIR);
        let new = dir.join(CACHE_DIR);
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("Aeolak.webp"), b"x").unwrap();
        std::fs::write(new.join("icon.png"), b"x").unwrap();

        remove_old_cache(&dir);
        for _ in 0..200 {
            if !old.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!old.exists());
        assert!(new.join("icon.png").exists());
        // Nothing to remove the next time.
        remove_old_cache(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

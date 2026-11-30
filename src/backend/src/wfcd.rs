use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;
use std::sync::Mutex;
use tracing::{info, warn};

pub use hexdesk_catalogue::sources::CATEGORIES;
use hexdesk_catalogue::sources::{self, wiki, Source};
use hexdesk_items::Index;

/// The details index of the category files the last build stored. A file
/// not stored yet leaves its items out.
pub fn stored_details() -> Index {
    let files: Vec<(&str, serde_json::Value)> = hexdesk_catalogue::DETAIL_CATEGORIES
        .iter()
        .filter_map(|c| Some((*c, serde_json::from_str(&cached_body(c)?).ok()?)))
        .collect();
    let refs: Vec<(&str, &serde_json::Value)> = files.iter().map(|(c, v)| (*c, v)).collect();
    hexdesk_catalogue::details_index(&refs)
}

pub use hexdesk_catalogue::{fallback_items, FetchResult, RecipeComponent, RelicReward, WfcdItem};

use crate::cache::{self, Fetched};

/// The relic reward names on the wiki. An unreachable page adds nothing.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
fn fetch_wiki_reward_names() -> HashSet<String> {
    wiki::parse_reward_names(
        crate::net::get_text(wiki::VOID_MODULE_URL).ok().as_deref(),
        crate::net::get_text(wiki::BY_RELIC_URL).ok().as_deref(),
    )
}

/// Where the raw upstream bodies live between builds.
///
/// Keeping them means an upstream commit to one file re-downloads that file
/// rather than all twenty-three.
trait BodyStore: Sync {
    fn read(&self, name: &str) -> Option<String>;
    fn write(&self, name: &str, body: &str);
}

struct DiskStore;

impl DiskStore {
    fn dir() -> std::path::PathBuf {
        let dir = crate::paths::cache_dir().join("catalogue");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn etags_path() -> std::path::PathBuf {
        Self::dir().join("etags.json")
    }

    fn read_etags() -> Option<String> {
        std::fs::read_to_string(Self::etags_path()).ok()
    }

    fn write_etags(etags: &str) {
        if let Err(e) = hexdesk_persist::atomic_write(&Self::etags_path(), etags.as_bytes()) {
            warn!("cannot store catalogue ETags: {e}");
        }
    }
}

/// The stored body of one catalogue source, such as "Mods", as last downloaded.
pub fn cached_body(name: &str) -> Option<String> {
    DiskStore.read(name)
}

pub fn clear_cached_etags() {
    let _ = std::fs::remove_file(DiskStore::etags_path());
}

impl BodyStore for DiskStore {
    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(Self::dir().join(format!("{name}.json"))).ok()
    }

    fn write(&self, name: &str, body: &str) {
        let path = Self::dir().join(format!("{name}.json"));
        if let Err(e) = hexdesk_persist::atomic_write(&path, body.as_bytes()) {
            warn!("cannot store {name}: {e}");
        }
    }
}

/// A conditional GET, injected so the resolution table below can be tested
/// without a network.
type FetchFn<'a> = dyn Fn(&str, Option<&str>) -> Result<Fetched<String>, String> + Sync + 'a;

/// What the server said when asked about one source.
enum Probe {
    Unchanged,
    /// The body as it arrived, kept unparsed so it reaches the store byte for
    /// byte and is only turned into a tree once.
    Body(String, Option<String>),
    /// Every mirror failed, or answered with something that would not parse.
    Failed(String),
}

/// Ask about one source, taking the first mirror that answers with usable JSON.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all, fields(source = %spec.name, answer, bytes))]
fn probe_source(spec: &Source, etag: Option<&str>, force: bool, fetch: &FetchFn<'_>) -> Probe {
    let span = tracing::Span::current();
    let sent = if force { None } else { etag };
    let mut last = format!("{} unavailable", spec.name);
    for url in &spec.urls {
        match fetch(url, sent) {
            Ok(Fetched::NotModified) => {
                span.record("answer", "unchanged");
                return Probe::Unchanged;
            }
            // Validated but not kept: a mirror that answers with something
            // unparseable should fall through to the next one, and the tree is
            // only wanted once, in `resolve_source`.
            Ok(Fetched::New(body, new_etag)) => {
                match serde_json::from_str::<serde::de::IgnoredAny>(&body) {
                    Ok(_) => {
                        span.record("answer", "body");
                        span.record("bytes", body.len());
                        return Probe::Body(body, new_etag);
                    }
                    Err(e) => {
                        warn!("{url}: {e}");
                        last = e.to_string();
                    }
                }
            }
            Err(e) => {
                warn!("{url}: {e}");
                last = e;
            }
        }
    }
    span.record("answer", "failed");
    Probe::Failed(last)
}

/// One source's contribution to this build.
struct Resolved {
    json: Option<serde_json::Value>,
    etag: Option<String>,
}

/// Turn a probe into a body, reaching for the stored copy where the server did
/// not supply one.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all, fields(source = %spec.name, origin))]
fn resolve_source(
    spec: &Source,
    etag: Option<&str>,
    probe: Probe,
    fetch: &FetchFn<'_>,
    store: &dyn BodyStore,
) -> Resolved {
    let span = tracing::Span::current();
    let kept = || etag.map(str::to_string);
    match probe {
        Probe::Body(body, new_etag) => {
            span.record("origin", "network");
            store.write(&spec.name, &body);
            Resolved {
                json: serde_json::from_str(&body).ok(),
                etag: new_etag,
            }
        }
        Probe::Unchanged => match store
            .read(&spec.name)
            .and_then(|b| serde_json::from_str(&b).ok())
        {
            Some(json) => {
                span.record("origin", "store");
                Resolved {
                    json: Some(json),
                    etag: kept(),
                }
            }
            // The ETag outlived the body it described. Ask again without it.
            None => match probe_source(spec, None, true, fetch) {
                Probe::Body(body, new_etag) => {
                    span.record("origin", "refetched");
                    warn!("{}: the stored body was gone; fetched it again", spec.name);
                    store.write(&spec.name, &body);
                    Resolved {
                        json: serde_json::from_str(&body).ok(),
                        etag: new_etag,
                    }
                }
                _ => {
                    span.record("origin", "missing");
                    Resolved {
                        json: None,
                        etag: None,
                    }
                }
            },
        },
        Probe::Failed(e) => {
            match store
                .read(&spec.name)
                .and_then(|b| serde_json::from_str(&b).ok())
            {
                Some(json) => {
                    span.record("origin", "stale");
                    warn!("{}: {e}, building from the stored copy", spec.name);
                    Resolved {
                        json: Some(json),
                        etag: kept(),
                    }
                }
                None => {
                    span.record("origin", "missing");
                    Resolved {
                        json: None,
                        etag: None,
                    }
                }
            }
        }
    }
}

/// Probe every source, four at a time.
///
/// The bodies are megabytes each over one connection apiece, so this is waiting
/// on the network rather than on a CPU.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all, fields(sources = specs.len(), force))]
fn probe_all(
    specs: &[Source],
    etags: &BTreeMap<String, String>,
    force: bool,
    fetch: &FetchFn<'_>,
) -> Vec<Probe> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, Probe)>> = Mutex::new(Vec::with_capacity(specs.len()));

    std::thread::scope(|scope| {
        for _ in 0..4.min(specs.len()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(spec) = specs.get(i) else { return };
                let probe = probe_source(
                    spec,
                    etags.get(&spec.name).map(String::as_str),
                    force,
                    fetch,
                );
                out.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((i, probe));
            });
        }
    });

    let mut probes = out.into_inner().unwrap_or_else(|e| e.into_inner());
    probes.sort_by_key(|(i, _)| *i);
    probes.into_iter().map(|(_, p)| p).collect()
}

/// Rebuild the catalogue unless every source says nothing has moved.
///
/// `prev_etags` is what the last successful build stored; `force` asks for the
/// bodies regardless of it, and still uses it to tell an outage apart from a
/// source that was never there.
/// A new build comes with the details index of the same category files.
pub fn fetch_items(
    prev_etags: Option<&str>,
    force: bool,
) -> Result<Fetched<(FetchResult, Index)>, String> {
    // Keep ETag reads and writes inside the lock so a queued non-forced caller
    // conditionally validates the catalogue produced by the preceding caller.
    static FETCH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = FETCH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let persisted_etags = DiskStore::read_etags();
    let etags = prev_etags.or(persisted_etags.as_deref());
    let fetched = fetch_items_with(
        etags,
        force,
        &|url, etag| cache::get_conditional(url, etag),
        &DiskStore,
    )?;
    if let Fetched::New(_, Some(etags)) = &fetched {
        DiskStore::write_etags(etags);
    }
    Ok(fetched)
}

#[tracing::instrument(target = "hexdesk::catalogue", level = "info", skip_all, fields(force))]
fn fetch_items_with(
    prev_etags: Option<&str>,
    force: bool,
    fetch: &FetchFn<'_>,
    store: &dyn BodyStore,
) -> Result<Fetched<(FetchResult, Index)>, String> {
    let prev: BTreeMap<String, String> = prev_etags
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let specs = sources::sources();

    let probes = probe_all(&specs, &prev, force, fetch);
    let unchanged = probes
        .iter()
        .filter(|p| matches!(p, Probe::Unchanged))
        .count();
    let failed = probes
        .iter()
        .filter(|p| matches!(p, Probe::Failed(_)))
        .count();
    info!(
        sources = specs.len(),
        unchanged,
        downloaded = specs.len() - unchanged - failed,
        failed,
        "catalogue sources probed"
    );
    if unchanged == probes.len() {
        return Ok(Fetched::NotModified);
    }

    let mut etags: BTreeMap<String, String> = BTreeMap::new();
    let mut bodies: HashMap<&str, serde_json::Value> = HashMap::with_capacity(specs.len());
    for (spec, probe) in specs.iter().zip(probes) {
        let etag = prev.get(&spec.name).map(String::as_str);
        let resolved = resolve_source(spec, etag, probe, fetch, store);
        // A required source that answered on the last build and cannot be
        // reached now would rebuild the catalogue without its recipes or relic
        // rewards, and that hollowed-out payload would then be cached over the
        // good one for a day. Failing instead leaves the ladder to serve the
        // previous copy. Non-required sources (Arcanes) are skipped on failure
        // regardless of whether we hold a cached ETag for them.
        let Some(json) = resolved.json else {
            if spec.required {
                return Err(format!("{} unavailable", spec.name));
            }
            continue;
        };
        if let Some(tag) = resolved.etag {
            etags.insert(spec.name.clone(), tag);
        }
        bodies.insert(spec.name.as_str(), json);
    }

    let categories: Vec<(&str, &serde_json::Value)> = CATEGORIES
        .iter()
        .filter_map(|c| Some((*c, bodies.get(c)?)))
        .collect();

    info!(categories = categories.len(), "catalogue sources assembled");
    let mut result = hexdesk_catalogue::build(hexdesk_catalogue::Bodies {
        categories: &categories,
        recipes: bodies.get(sources::EXPORT_RECIPES),
        syndicates: bodies.get(sources::SYNDICATES),
        relics: bodies.get("Relics"),
        resources: bodies.get(sources::EXPORT_RESOURCES),
        dict: bodies.get(sources::DICT_EN),
        ducat_exceptions: bodies.get(sources::DUCAT_EXCEPTIONS),
    })?;
    // Fetched outside the builder, so the builder runs on its inputs alone.
    // Not blocking on failure: an unreachable wiki leaves the existing
    // prime/forma filters in the overlay catalog builder to decide.
    result.wiki_reward_names = fetch_wiki_reward_names();
    info!(
        items = result.items.len(),
        recipes = result.recipes.len(),
        relic_rewards = result.relic_rewards.len(),
        syndicates = result.syndicate_catalog.len(),
        dispositions = result.weapon_dispositions.len(),
        "catalogue rebuilt"
    );

    let details = hexdesk_catalogue::details_index(&categories);

    Ok(Fetched::New(
        (result, details),
        serde_json::to_string(&etags).ok(),
    ))
}

/// Fetch the LZMA-compressed Warframe public export index and return a map of
/// endpoint filename → full URL (e.g. "ExportRecipes_en.json!HASH" → full URL).
#[allow(dead_code)]
fn fetch_export_index() -> Result<Vec<String>, String> {
    let index_url = "https://origin.warframe.com/PublicExport/index_en.txt.lzma";
    let compressed = crate::net::get(index_url, None).map_err(|e| format!("index fetch: {}", e))?;

    // Decompress LZMA1 "alone" format (13-byte header + raw stream)
    let mut decompressed = Vec::new();
    lzma_rs::lzma_decompress(&mut Cursor::new(&compressed), &mut decompressed)
        .map_err(|e| format!("lzma decompress: {}", e))?;

    let text = String::from_utf8_lossy(&decompressed);
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .collect())
}

// ─── Drop data ───────────────────────────────────────────────────────────────

const DROP_DATA_URL: &str =
    "https://raw.githubusercontent.com/WFCD/warframe-drop-data/gh-pages/data/all.json";
const DROP_DATA_CACHE: &str = "drop-data-v1.json";
const DROP_DATA_TTL: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

fn fetch_drop_data(etag: Option<&str>) -> Result<crate::cache::Fetched<serde_json::Value>, String> {
    match crate::cache::get_conditional(DROP_DATA_URL, etag)? {
        crate::cache::Fetched::NotModified => Ok(crate::cache::Fetched::NotModified),
        crate::cache::Fetched::New(body, new_etag) => {
            let value: serde_json::Value =
                serde_json::from_str(&body).map_err(|e| format!("drop-data parse: {e}"))?;
            Ok(crate::cache::Fetched::New(value, new_etag))
        }
    }
}

#[tauri::command]
pub async fn get_drop_data(force: Option<bool>) -> Result<serde_json::Value, String> {
    let force = force.unwrap_or(false);
    let (data, _source, warning) = crate::cache::get_or_refresh(
        DROP_DATA_CACHE,
        if force {
            std::time::Duration::ZERO
        } else {
            DROP_DATA_TTL
        },
        fetch_drop_data,
    );
    if let Some(w) = warning {
        tracing::warn!("{w}");
    }
    data.ok_or_else(|| "drop data unavailable".to_string())
}

pub fn refresh_drop_data(_app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let ttl = if force {
        std::time::Duration::ZERO
    } else {
        DROP_DATA_TTL
    };
    let (_, _source, warning) = crate::cache::get_or_refresh(DROP_DATA_CACHE, ttl, fetch_drop_data);
    if let Some(w) = warning {
        tracing::warn!("{w}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemStore(Mutex<HashMap<String, String>>);

    impl MemStore {
        fn with(name: &str, body: &str) -> Self {
            let store = Self::default();
            store.write(name, body);
            store
        }
    }

    impl BodyStore for MemStore {
        fn read(&self, name: &str) -> Option<String> {
            self.0
                .lock()
                .expect("no test panics while holding this")
                .get(name)
                .cloned()
        }

        fn write(&self, name: &str, body: &str) {
            self.0
                .lock()
                .expect("no test panics while holding this")
                .insert(name.to_string(), body.to_string());
        }
    }

    fn spec() -> Source {
        Source {
            name: "Mods".into(),
            urls: vec!["https://example/Mods.json".into()],
            required: true,
        }
    }

    fn never(_: &str, _: Option<&str>) -> Result<Fetched<String>, String> {
        panic!("no request expected")
    }

    #[test]
    fn fresh_body_is_used_and_stored() {
        let store = MemStore::default();
        let probe = Probe::Body("[1]".to_string(), Some("new".into()));
        let out = resolve_source(&spec(), Some("old"), probe, &never, &store);

        assert_eq!(out.json, Some(serde_json::json!([1])));
        assert_eq!(out.etag.as_deref(), Some("new"));
        assert_eq!(store.read("Mods").as_deref(), Some("[1]"));
    }

    #[test]
    fn confirmed_body_comes_back_from_the_store() {
        let store = MemStore::with("Mods", "[2]");
        let out = resolve_source(&spec(), Some("old"), Probe::Unchanged, &never, &store);

        assert_eq!(out.json, Some(serde_json::json!([2])));
        assert_eq!(out.etag.as_deref(), Some("old"));
    }

    #[test]
    fn confirmation_without_a_stored_body_refetches_unconditionally() {
        let store = MemStore::default();
        let sent: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
        let fetch = |_: &str, etag: Option<&str>| {
            sent.lock()
                .expect("no panic in this closure")
                .push(etag.map(str::to_string));
            Ok(Fetched::New("[3]".to_string(), Some("fetched".into())))
        };

        let out = resolve_source(&spec(), Some("old"), Probe::Unchanged, &fetch, &store);

        assert_eq!(out.json, Some(serde_json::json!([3])));
        assert_eq!(out.etag.as_deref(), Some("fetched"));
        assert_eq!(
            sent.into_inner().expect("no panic in this closure"),
            vec![None]
        );
    }

    #[test]
    fn a_failed_source_falls_back_to_the_stored_body() {
        let store = MemStore::with("Mods", "[4]");
        let out = resolve_source(
            &spec(),
            Some("old"),
            Probe::Failed("timed out".into()),
            &never,
            &store,
        );

        assert_eq!(out.json, Some(serde_json::json!([4])));
        assert_eq!(out.etag.as_deref(), Some("old"));
    }

    #[test]
    fn a_failed_source_with_nothing_stored_yields_no_body() {
        let store = MemStore::default();
        let out = resolve_source(
            &spec(),
            None,
            Probe::Failed("timed out".into()),
            &never,
            &store,
        );

        assert!(out.json.is_none());
        assert!(out.etag.is_none());
    }
}

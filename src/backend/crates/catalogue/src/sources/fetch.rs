//! Probing the upstream sources and resolving them into one build.
//!
//! The caller injects the conditional fetch and the body store, so this runs
//! without any I/O: it decides which sources to ask about, which stored copy
//! to fall back to, and whether anything changed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use hexdesk_items::Index;
use hexdesk_model::Fetched;
use tracing::{info, warn};

use super::{
    Source, CATEGORIES, DICT_EN, DUCAT_EXCEPTIONS, EXPORT_RECIPES, EXPORT_RESOURCES, SYNDICATES,
};

/// Where raw upstream bodies live between builds, keyed by source name.
pub trait BodyStore: Sync {
    fn read(&self, name: &str) -> Option<String>;
    fn write(&self, name: &str, body: &str);
}

/// A conditional GET, injected so the resolution table can be tested without
/// a network.
pub type FetchFn<'a> = dyn Fn(&str, Option<&str>) -> Result<Fetched<String>, String> + Sync + 'a;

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
/// source that was never there. `wiki_reward_names` is fetched by the caller,
/// so the builder runs on its inputs alone.
/// A new build comes with the details index of the same category files.
#[tracing::instrument(target = "hexdesk::catalogue", level = "info", skip_all, fields(force))]
pub fn fetch_sources(
    prev_etags: Option<&str>,
    force: bool,
    wiki_reward_names: HashSet<String>,
    fetch: &FetchFn<'_>,
    store: &dyn BodyStore,
) -> Result<Fetched<(crate::FetchResult, Index)>, String> {
    let prev: BTreeMap<String, String> = prev_etags
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let specs = super::sources();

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
    let mut result = crate::build(crate::Bodies {
        categories: &categories,
        recipes: bodies.get(EXPORT_RECIPES),
        syndicates: bodies.get(SYNDICATES),
        relics: bodies.get("Relics"),
        resources: bodies.get(EXPORT_RESOURCES),
        dict: bodies.get(DICT_EN),
        ducat_exceptions: bodies.get(DUCAT_EXCEPTIONS),
    })?;
    result.wiki_reward_names = wiki_reward_names;
    info!(
        items = result.items.len(),
        recipes = result.recipes.len(),
        relic_rewards = result.relic_rewards.len(),
        syndicates = result.syndicate_catalog.len(),
        dispositions = result.weapon_dispositions.len(),
        "catalogue rebuilt"
    );

    let details = crate::details_index(&categories);

    Ok(Fetched::New(
        (result, details),
        serde_json::to_string(&etags).ok(),
    ))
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

//! Probing the upstream sources and resolving them into one build.
//!
//! The caller injects the conditional fetch and the body store, so this runs
//! without any I/O: it decides which sources to ask about, which stored copy
//! to fall back to, and whether anything changed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use hexdesk_items::Index;
use hexdesk_model::{Bounds, Fetched};
use tracing::{info, warn};

use super::check::{self, BodyError};
use super::{
    Source, CATEGORIES, DICT_EN, DUCAT_EXCEPTIONS, EXPORT_RECIPES, EXPORT_RESOURCES,
    EXPORT_VENDORS, SYNDICATES,
};

/// Where raw upstream bodies live between builds, keyed by source name.
pub trait BodyStore: Sync {
    fn read(&self, name: &str) -> Option<String>;
    /// Stores an accepted body with the ETag it came with.
    fn write(&self, name: &str, body: &str, etag: Option<&str>);
}

/// A conditional GET, injected so the resolution table can be tested without
/// a network.
pub type FetchFn<'a> = dyn Fn(&str, Option<&str>) -> Result<Fetched<String>, String> + Sync + 'a;

/// What the server said when asked about one source.
enum Probe {
    Unchanged,
    Body(Body),
    /// Every mirror failed, or answered with a body that is refused.
    Failed(String),
}

/// A checked body: as it arrived, so it reaches the store byte for byte, and
/// as the tree it was checked in.
struct Body {
    text: String,
    json: serde_json::Value,
    etag: Option<String>,
}

/// Ask about one source, taking the first mirror whose body passes its checks.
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
            // A refused body falls through to the next mirror.
            Ok(Fetched::New(text, etag)) => match check::parse(spec.shape, spec.bounds, &text) {
                Ok(json) => {
                    span.record("answer", "body");
                    span.record("bytes", text.len());
                    return Probe::Body(Body { text, json, etag });
                }
                Err(e) => {
                    warn!(source = %spec.name, %url, bytes = text.len(), reason = %e, "Catalogue body rejected");
                    last = e.to_string();
                }
            },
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
    /// A new body, stored once the whole build succeeds.
    staged: Option<String>,
}

impl Resolved {
    fn new(body: Body) -> Resolved {
        Resolved {
            json: Some(body.json),
            etag: body.etag,
            staged: Some(body.text),
        }
    }

    fn stored(json: serde_json::Value, etag: Option<&str>) -> Resolved {
        Resolved {
            json: Some(json),
            etag: etag.map(str::to_string),
            staged: None,
        }
    }

    fn missing() -> Resolved {
        Resolved {
            json: None,
            etag: None,
            staged: None,
        }
    }
}

/// The stored copy of a source, when there is one that passes its checks.
fn stored_body(spec: &Source, store: &dyn BodyStore) -> Option<serde_json::Value> {
    let text = store.read(&spec.name)?;
    match check::parse(spec.shape, spec.bounds, &text) {
        Ok(json) => Some(json),
        Err(e) => {
            warn!(source = %spec.name, bytes = text.len(), reason = %e, "Stored catalogue body rejected");
            None
        }
    }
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
    match probe {
        Probe::Body(body) => {
            span.record("origin", "network");
            Resolved::new(body)
        }
        Probe::Unchanged => match stored_body(spec, store) {
            Some(json) => {
                span.record("origin", "store");
                Resolved::stored(json, etag)
            }
            // The ETag outlived the body it described. Ask again without it.
            None => match probe_source(spec, None, true, fetch) {
                Probe::Body(body) => {
                    span.record("origin", "refetched");
                    warn!("{}: no usable stored body; fetched it again", spec.name);
                    Resolved::new(body)
                }
                _ => {
                    span.record("origin", "missing");
                    Resolved::missing()
                }
            },
        },
        Probe::Failed(e) => match stored_body(spec, store) {
            Some(json) => {
                span.record("origin", "stale");
                warn!("{}: {e}, building from the stored copy", spec.name);
                Resolved::stored(json, etag)
            }
            None => {
                span.record("origin", "missing");
                Resolved::missing()
            }
        },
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
/// A new build comes with the details index of the same category files. The
/// new bodies reach the store only when the whole build succeeds.
pub fn fetch_sources(
    prev_etags: Option<&str>,
    force: bool,
    wiki_reward_names: HashSet<String>,
    fetch: &FetchFn<'_>,
    store: &dyn BodyStore,
) -> Result<Fetched<(crate::FetchResult, Index)>, String> {
    fetch_checked(
        &super::sources(),
        &BUILD_LIMITS,
        prev_etags,
        force,
        wiki_reward_names,
        fetch,
        store,
    )
}

/// How many records a finished build may hold.
struct BuildLimits {
    items: Bounds,
    recipes: Bounds,
    relic_rewards: Bounds,
}

const BUILD_LIMITS: BuildLimits = BuildLimits {
    items: Bounds::around(19_572),
    recipes: Bounds::around(1334),
    relic_rewards: Bounds::around(6398),
};

impl BuildLimits {
    /// A build without a recipe source has no recipes, which is not a fault
    /// of the build.
    fn check(&self, result: &crate::FetchResult, has_recipes: bool) -> Result<(), BodyError> {
        let counts = [
            (self.items, "catalogue items", result.items.len(), true),
            (self.recipes, "recipes", result.recipes.len(), has_recipes),
            (
                self.relic_rewards,
                "relic rewards",
                result.relic_rewards.len(),
                true,
            ),
        ];
        for (bounds, what, count, expected) in counts {
            if expected {
                bounds.check(what, count).map_err(BodyError::Count)?;
            }
        }
        Ok(())
    }
}

#[tracing::instrument(target = "hexdesk::catalogue", level = "info", skip_all, fields(force))]
fn fetch_checked(
    specs: &[Source],
    limits: &BuildLimits,
    prev_etags: Option<&str>,
    force: bool,
    wiki_reward_names: HashSet<String>,
    fetch: &FetchFn<'_>,
    store: &dyn BodyStore,
) -> Result<Fetched<(crate::FetchResult, Index)>, String> {
    let prev: BTreeMap<String, String> = prev_etags
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let probes = probe_all(specs, &prev, force, fetch);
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
    let mut staged: Vec<(&str, String)> = Vec::new();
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
            if spec.required
                || (matches!(
                    spec.name.as_str(),
                    super::EXPORT_SYNDICATES | super::EXPORT_BUNDLES
                ) && etag.is_some())
            {
                return Err(format!("{} unavailable", spec.name));
            }
            continue;
        };
        if let Some(tag) = resolved.etag {
            etags.insert(spec.name.clone(), tag);
        }
        if let Some(text) = resolved.staged {
            staged.push((spec.name.as_str(), text));
        }
        bodies.insert(spec.name.as_str(), json);
    }

    let categories: Vec<(&str, &serde_json::Value)> = CATEGORIES
        .iter()
        .filter_map(|c| Some((*c, bodies.get(c)?)))
        .collect();

    info!(categories = categories.len(), "catalogue sources assembled");
    let vendor_name_tables: Vec<_> = super::VENDOR_NAME_TABLES
        .iter()
        .filter_map(|&(key, _, _, _)| bodies.get(key))
        .collect();
    let mut result = crate::build(crate::Bodies {
        categories: &categories,
        recipes: bodies.get(EXPORT_RECIPES),
        syndicates: bodies.get(SYNDICATES),
        export_syndicates: bodies.get(super::EXPORT_SYNDICATES),
        relics: bodies.get("Relics"),
        resources: bodies.get(EXPORT_RESOURCES),
        dict: bodies.get(DICT_EN),
        ducat_exceptions: bodies.get(DUCAT_EXCEPTIONS),
        vendors: bodies.get(EXPORT_VENDORS),
        bundles: bodies.get(super::EXPORT_BUNDLES),
        nightwave: bodies.get(super::EXPORT_NIGHTWAVE),
        rewards: bodies.get(super::EXPORT_REWARDS),
        drop_tables: bodies.get(super::DROP_TABLES),
        challenges: bodies.get(super::EXPORT_CHALLENGES),
        credit_bundles: bodies.get(super::EXPORT_CREDIT_BUNDLES),
        vendor_name_tables: &vendor_name_tables,
    })?;
    if let Err(e) = limits.check(&result, bodies.contains_key(EXPORT_RECIPES)) {
        warn!(reason = %e, "Catalogue build rejected");
        return Err(e.to_string());
    }
    result.wiki_reward_names = wiki_reward_names;
    info!(
        items = result.items.len(),
        recipes = result.recipes.len(),
        relic_rewards = result.relic_rewards.len(),
        syndicates = result.syndicate_catalog.len(),
        vendors = result.vendors.len(),
        dispositions = result.weapon_dispositions.len(),
        nightwave_challenges = result.nightwave_challenges.len(),
        reward_tables = result.reward_tables.len(),
        bounty_challenges = result.bounty_challenges.len(),
        "catalogue rebuilt"
    );

    let details = crate::details_index(&categories);

    for (name, text) in &staged {
        store.write(name, text, etags.get(*name).map(String::as_str));
    }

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
            store.write(name, body, None);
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

        fn write(&self, name: &str, body: &str, _etag: Option<&str>) {
            self.0
                .lock()
                .expect("no test panics while holding this")
                .insert(name.to_string(), body.to_string());
        }
    }

    /// A body of the items `/a` and `/b`, with `name` to tell bodies apart.
    fn items(name: &str) -> String {
        serde_json::json!([
            { "uniqueName": "/a", "name": name },
            { "uniqueName": "/b", "name": name },
        ])
        .to_string()
    }

    fn tree(text: &str) -> Option<serde_json::Value> {
        serde_json::from_str(text).ok()
    }

    fn spec() -> Source {
        Source {
            name: "Mods".into(),
            urls: vec!["https://example/Mods.json".into()],
            required: true,
            shape: super::super::Shape::Items,
            bounds: Bounds::new(2, 4),
        }
    }

    fn never(_: &str, _: Option<&str>) -> Result<Fetched<String>, String> {
        panic!("no request expected")
    }

    fn answering(body: String) -> impl Fn(&str, Option<&str>) -> Result<Fetched<String>, String> {
        move |_, _| Ok(Fetched::New(body.clone(), Some("new".into())))
    }

    #[test]
    fn fresh_body_is_used_and_staged_but_not_stored() {
        let store = MemStore::default();
        let probe = probe_source(&spec(), Some("old"), false, &answering(items("new")));
        let out = resolve_source(&spec(), Some("old"), probe, &never, &store);

        assert_eq!(out.json, tree(&items("new")));
        assert_eq!(out.etag.as_deref(), Some("new"));
        assert_eq!(out.staged, Some(items("new")));
        assert_eq!(store.read("Mods"), None);
    }

    #[test]
    fn a_refused_body_leaves_the_stored_copy_and_its_etag_in_use() {
        for body in ["<html>", "{}", "[]", r#"[{"uniqueName":"/a","name":"A"}]"#] {
            let store = MemStore::with("Mods", &items("stored"));
            let probe = probe_source(&spec(), Some("old"), false, &answering(body.to_string()));
            assert!(matches!(probe, Probe::Failed(_)), "{body}");
            let out = resolve_source(&spec(), Some("old"), probe, &never, &store);

            assert_eq!(out.json, tree(&items("stored")));
            assert_eq!(out.etag.as_deref(), Some("old"));
            assert_eq!(out.staged, None);
        }
    }

    #[test]
    fn a_refused_mirror_falls_through_to_the_next() {
        let mut spec = spec();
        spec.urls = vec!["https://example/bad".into(), "https://example/good".into()];
        let fetch = |url: &str, _: Option<&str>| {
            let body = if url.ends_with("bad") {
                "[]".to_string()
            } else {
                items("good")
            };
            Ok(Fetched::New(body, None))
        };
        match probe_source(&spec, None, false, &fetch) {
            Probe::Body(body) => assert_eq!(body.text, items("good")),
            _ => panic!("the second mirror answers"),
        }
    }

    #[test]
    fn confirmed_body_comes_back_from_the_store() {
        let store = MemStore::with("Mods", &items("stored"));
        let out = resolve_source(&spec(), Some("old"), Probe::Unchanged, &never, &store);

        assert_eq!(out.json, tree(&items("stored")));
        assert_eq!(out.etag.as_deref(), Some("old"));
    }

    #[test]
    fn confirmation_without_a_usable_stored_body_refetches_unconditionally() {
        for store in [MemStore::default(), MemStore::with("Mods", "[]")] {
            let sent: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
            let fetch = |_: &str, etag: Option<&str>| {
                sent.lock()
                    .expect("no panic in this closure")
                    .push(etag.map(str::to_string));
                Ok(Fetched::New(items("fetched"), Some("fetched".into())))
            };

            let out = resolve_source(&spec(), Some("old"), Probe::Unchanged, &fetch, &store);

            assert_eq!(out.json, tree(&items("fetched")));
            assert_eq!(out.etag.as_deref(), Some("fetched"));
            assert_eq!(
                sent.into_inner().expect("no panic in this closure"),
                vec![None]
            );
        }
    }

    #[test]
    fn a_failed_source_falls_back_to_the_stored_body() {
        let store = MemStore::with("Mods", &items("stored"));
        let out = resolve_source(
            &spec(),
            Some("old"),
            Probe::Failed("timed out".into()),
            &never,
            &store,
        );

        assert_eq!(out.json, tree(&items("stored")));
        assert_eq!(out.etag.as_deref(), Some("old"));
    }

    #[test]
    fn a_failed_source_with_nothing_usable_stored_yields_no_body() {
        for store in [MemStore::default(), MemStore::with("Mods", "[]")] {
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

    fn limits(items: Bounds) -> BuildLimits {
        BuildLimits {
            items,
            recipes: Bounds::new(0, 9),
            relic_rewards: Bounds::new(0, 9),
        }
    }

    fn build(
        limits: &BuildLimits,
        specs: &[Source],
        store: &MemStore,
        fetch: &FetchFn<'_>,
    ) -> Result<Fetched<(crate::FetchResult, Index)>, String> {
        fetch_checked(specs, limits, None, false, HashSet::new(), fetch, store)
    }

    #[test]
    fn bodies_are_stored_when_the_build_succeeds() {
        let store = MemStore::default();
        let built = build(
            &limits(Bounds::new(0, 9)),
            &[spec()],
            &store,
            &answering(items("new")),
        );
        assert!(built.is_ok());
        assert_eq!(store.read("Mods"), Some(items("new")));
    }

    #[test]
    fn no_body_is_stored_when_the_build_is_refused_or_a_source_is_missing() {
        let store = MemStore::with("Mods", &items("stored"));
        let refused = build(
            &limits(Bounds::new(100, 200)),
            &[spec()],
            &store,
            &answering(items("new")),
        );
        assert!(refused.is_err());
        assert_eq!(store.read("Mods"), Some(items("stored")));

        let mut missing = spec();
        missing.name = "Relics".into();
        missing.urls = vec!["https://example/Relics.json".into()];
        let fetch = |url: &str, _: Option<&str>| {
            if url.ends_with("Relics.json") {
                Err("timed out".to_string())
            } else {
                Ok(Fetched::New(items("new"), None))
            }
        };
        let store = MemStore::with("Mods", &items("stored"));
        assert!(build(
            &limits(Bounds::new(0, 9)),
            &[spec(), missing],
            &store,
            &fetch
        )
        .is_err());
        assert_eq!(store.read("Mods"), Some(items("stored")));
    }
}

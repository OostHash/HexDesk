//! The worldstate, its names and the Steam news: the published copy the app
//! shares, and fetching and refreshing them.

use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use hexdesk_data::{Fetched, Source};
use hexdesk_model::Request;
use hexdesk_worldstate::{
    check_names, check_news, check_worldstate, AnswerError, Arbitrations, BountyCycle, CycleNames,
    Incursions, Names, NamesKind, TraderMemory,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{Emitter, Manager};
use tracing::warn;

use crate::app::state::AppState;
use crate::app::{clock, events};
use crate::runtime::provenance;

/// The worldstate, its names and the news as last fetched.
#[derive(Default)]
pub(crate) struct Worldstate {
    raw: RwLock<Option<Arc<serde_json::Value>>>,
    names: RwLock<Arc<Names>>,
    news: RwLock<Option<Arc<serde_json::Value>>>,
    /// The bounties of the Zariman, Cavia and the Hex. It can have ended.
    cycle: RwLock<Option<Arc<BountyCycle>>>,
    /// The Steel Path Incursions per day. It can lack today.
    incursions: RwLock<Option<Arc<Incursions>>>,
    /// The arbitration of every hour. It can lack the current one.
    arbitrations: RwLock<Option<Arc<Arbitrations>>>,
    /// The last valid offers of Baro Ki'Teer and Varzia.
    traders: RwLock<Arc<TraderMemory>>,
}

/// Where the last valid trader offers are kept. It is observed data, not
/// derived from a build, so a version change leaves it in place.
const TRADERS_FILE: &str = "trader_offers.json";

/// The last bounty cycle as it was answered, so a restart during the cycle
/// needs no request.
const CYCLE_FILE: &str = "bounty_cycle.json";

/// The last schedule of the Steel Path Incursions as it was answered. It holds
/// years, so it is fetched again only once it lacks the current day.
const INCURSIONS_FILE: &str = "sp_incursions.txt";

/// The last schedule of the arbitrations as it was answered.
const ARBITRATIONS_FILE: &str = "arbitrations.txt";
/// How old the stored schedule of the arbitrations may be before it is fetched
/// again. It holds years, but can be corrected.
const ARBITRATIONS_AGE: Duration = Duration::from_secs(24 * 60 * 60);

impl Worldstate {
    /// Starts with the stored names and trader offers; the worldstate and
    /// news come with the first refresh.
    pub(crate) fn load(cache_dir: &Path) -> Worldstate {
        let traders = std::fs::read(cache_dir.join(TRADERS_FILE))
            .map(|bytes| TraderMemory::from_stored(&bytes))
            .unwrap_or_default();
        // One that has ended is refused, like an answer.
        let cycle = std::fs::read(cache_dir.join(CYCLE_FILE))
            .ok()
            .and_then(|bytes| BountyCycle::from_answer(&bytes, clock::now_millis()).ok());
        let incursions = std::fs::read(cache_dir.join(INCURSIONS_FILE))
            .ok()
            .and_then(|bytes| Incursions::from_answer(&bytes, clock::now_millis()).ok());
        let arbitrations = std::fs::read(cache_dir.join(ARBITRATIONS_FILE))
            .ok()
            .and_then(|bytes| Arbitrations::from_answer(&bytes, clock::now_millis()).ok());
        Worldstate {
            cycle: RwLock::new(cycle.map(Arc::new)),
            incursions: RwLock::new(incursions.map(Arc::new)),
            arbitrations: RwLock::new(arbitrations.map(Arc::new)),
            names: RwLock::new(Arc::new(stored_names(cache_dir))),
            traders: RwLock::new(Arc::new(traders)),
            ..Worldstate::default()
        }
    }

    pub(crate) fn traders(&self) -> Arc<TraderMemory> {
        Arc::clone(&self.traders.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// Takes in the trader offers of a checked worldstate, and stores them
    /// when they changed. A refused list is logged and changes nothing.
    fn remember_traders(&self, raw: &Value, cache_dir: &Path) {
        let (next, refused) = self.traders().remember(raw);
        for (trader, reason) in refused {
            warn!(target: "hexdesk::worldstate", ?trader, reason = %reason, "Trader offers rejected");
        }
        let Some(next) = next else { return };
        match serde_json::to_vec(&next) {
            Ok(bytes) => {
                if let Err(error) =
                    hexdesk_persist::atomic_write(&cache_dir.join(TRADERS_FILE), &bytes)
                {
                    warn!(target: "hexdesk::worldstate", %error, "Trader offers could not be stored");
                }
            }
            Err(error) => {
                warn!(target: "hexdesk::worldstate", %error, "Trader offers could not be serialized")
            }
        }
        *self.traders.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(next);
    }

    pub(crate) fn raw(&self) -> Option<Arc<serde_json::Value>> {
        self.raw.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn names(&self) -> Arc<Names> {
        Arc::clone(&self.names.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn news(&self) -> Option<Arc<serde_json::Value>> {
        self.news.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The last bounty cycle, whether or not it still runs.
    pub(crate) fn cycle(&self) -> Option<Arc<BountyCycle>> {
        self.cycle.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The last schedule of the Steel Path Incursions, whether or not it has
    /// today.
    pub(crate) fn incursions(&self) -> Option<Arc<Incursions>> {
        self.incursions
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn publish_incursions(&self, incursions: Incursions) {
        *self.incursions.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(incursions));
    }

    /// The last schedule of the arbitrations, whether or not it has the
    /// current hour.
    pub(crate) fn arbitrations(&self) -> Option<Arc<Arbitrations>> {
        self.arbitrations
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn publish_arbitrations(&self, arbitrations: Arbitrations) {
        *self.arbitrations.write().unwrap_or_else(|e| e.into_inner()) =
            Some(Arc::new(arbitrations));
    }

    fn publish_cycle(&self, cycle: BountyCycle) {
        *self.cycle.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(cycle));
    }

    pub(crate) fn publish_raw(&self, raw: serde_json::Value) {
        *self.raw.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(raw));
    }

    pub(crate) fn publish_news(&self, news: serde_json::Value) {
        *self.news.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(news));
    }

    pub(crate) fn publish_names(&self, names: Names) {
        *self.names.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(names);
    }
}

/// A stored WFCD names file: the body and the ETag it came with.
struct NamesFile {
    label: &'static str,
    body: &'static str,
    etag: &'static str,
    kind: NamesKind,
}

const LANGUAGES: NamesFile = NamesFile {
    label: "languages",
    body: "worldstate_languages.json",
    etag: "worldstate_languages.etag",
    kind: NamesKind::Languages,
};

const SOL_NODES: NamesFile = NamesFile {
    label: "solar nodes",
    body: "worldstate_sol_nodes.json",
    etag: "worldstate_sol_nodes.etag",
    kind: NamesKind::SolNodes,
};

fn read_json(path: &Path) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

/// The names stored in `cache_dir`; empty for a file that is missing. Nodes
/// the node file lacks are named from the export's node names.
fn stored_names(cache_dir: &Path) -> Names {
    let mut names = Names::new(
        &read_json(&cache_dir.join(LANGUAGES.body)),
        &read_json(&cache_dir.join(SOL_NODES.body)),
    );
    if let Some(nodes) = super::export_names::nodes() {
        names.fill_missing_nodes(nodes.iter());
    }
    names
}

/// Publishes the stored names again, after the export's node names changed.
pub(crate) fn republish_names(state: &AppState) {
    let dir = crate::app::paths::cache_dir();
    state.worldstate.publish_names(stored_names(&dir));
}

fn set_status(state: &AppState, name: &str, source: Source, warning: Option<String>) {
    state.cache.report(name, source, warning, clock::now_unix());
}

/// Reports a failed refresh: the last data stays in use when there is any.
fn failed(state: &AppState, name: &str, had_data: bool, error: String) -> Result<(), String> {
    let source = if had_data {
        Source::Stale
    } else {
        Source::Fallback
    };
    set_status(
        state,
        name,
        source,
        Some(format!("{name}: the refresh failed: {error}")),
    );
    Err(error)
}

/// Logs a body that is not used.
fn reject(source: &str, reason: &dyn std::fmt::Display, bytes: usize) {
    warn!(target: "hexdesk::worldstate", source, reason = %reason, bytes, "Source body rejected");
}

/// DE's worldstate is about 1 MB.
const WORLDSTATE_TIMEOUT: Duration = Duration::from_secs(20);
const NEWS_TIMEOUT: Duration = Duration::from_secs(10);
/// The bounty cycle is about 2 KB.
const BROWSE_TIMEOUT: Duration = Duration::from_secs(10);
const NAMES_TIMEOUT: Duration = Duration::from_secs(300);

/// Fetches `url` as JSON, with its body.
fn get_json<T: DeserializeOwned>(url: &str, timeout: Duration) -> Result<(T, Vec<u8>), String> {
    let options = hexdesk_net::Options {
        timeout: Some(timeout),
        ..hexdesk_net::Options::default()
    };
    let response = crate::app::net::client()
        .send_with(&hexdesk_net::Request::get(url), &options)
        .map_err(|error| error.to_string())?;
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    match serde_json::from_slice(&response.body) {
        Ok(json) => Ok((json, response.body)),
        Err(error) => {
            reject(url, &error, response.body.len());
            Err(error.to_string())
        }
    }
}

fn get_conditional(url: &str, etag: Option<&str>) -> Result<Fetched<String>, String> {
    let response = crate::app::net::client()
        .get_conditional(url, etag, Some(NAMES_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let Some(response) = response else {
        return Ok(Fetched::NotModified);
    };
    if !response.is_success() {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    let etag = response.header("etag").map(str::to_string);
    let body = String::from_utf8(response.body).map_err(|error| format!("{url}: {error}"))?;
    Ok(Fetched::New(body, etag))
}

/// Every 55 s: fetches the worldstate and publishes it when it is one.
pub(crate) fn refresh(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let had_data = state.worldstate.raw().is_some();
    let raw = match get_json::<Value>(
        &hexdesk_worldstate::api::worldstate().url,
        WORLDSTATE_TIMEOUT,
    ) {
        Ok((raw, body)) => match check_worldstate(&raw) {
            Ok(()) => {
                provenance::record_live("worldstate", &body);
                raw
            }
            Err(e) => {
                reject("worldstate", &e, body.len());
                return failed(&state, "worldstate", had_data, e.to_string());
            }
        },
        Err(e) => return failed(&state, "worldstate", had_data, e),
    };
    state
        .worldstate
        .remember_traders(&raw, &crate::app::paths::cache_dir());
    state.worldstate.publish_raw(raw);
    set_status(&state, "worldstate", Source::Refreshed, None);
    let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    crate::runtime::fissure_alerts::check(app);
    Ok(())
}

/// The worldstate as it stands now, in the shape the frontend reads, with
/// the catalogue's item names; `None` until the first worldstate was
/// fetched.
pub(crate) fn parsed_worldstate(state: &AppState) -> Option<Value> {
    let raw = state.worldstate.raw()?;
    Some(parse_worldstate(
        &raw,
        &state.worldstate.names(),
        &state.catalogue.current(),
        state.worldstate.cycle().as_deref(),
    ))
}

/// `cycle` with the catalogue's challenge names.
pub(crate) fn cycle_names<'a>(
    cycle: &'a BountyCycle,
    catalogue: &'a hexdesk_catalogue::Catalogue,
) -> CycleNames<'a> {
    CycleNames {
        cycle,
        challenges: &catalogue.bounty_challenges,
    }
}

/// `raw` in the shape the frontend reads, with the catalogue's item and
/// challenge names.
pub(crate) fn parse_worldstate(
    raw: &Value,
    names: &Names,
    catalogue: &hexdesk_catalogue::Catalogue,
    cycle: Option<&BountyCycle>,
) -> Value {
    let catalog: std::collections::HashMap<String, String> = catalogue
        .items
        .iter()
        .map(|i| (i.unique_name.clone(), i.name.clone()))
        .collect();
    let now_ms = jiff::Timestamp::now().as_millisecond();
    hexdesk_worldstate::parse(
        raw,
        now_ms,
        names,
        &catalog,
        &catalogue.nightwave_challenges,
        cycle.map(|cycle| cycle_names(cycle, catalogue)),
    )
}

/// A source of browse.wf: one small file that is checked as a whole and used
/// for as long as it covers the current time.
struct BrowseSource<T> {
    /// The name its status and provenance are kept under.
    name: &'static str,
    request: fn() -> Request,
    /// The file in the cache folder that keeps the last valid answer.
    file: &'static str,
    read: fn(&[u8], i64) -> Result<T, AnswerError>,
    publish: fn(&Worldstate, T),
}

impl<T> BrowseSource<T> {
    /// Fetches the source, checks it, publishes it and stores the answer.
    /// `current` says whether the published copy still covers the current time;
    /// it stays in use when this fails.
    fn refresh(&self, app: &tauri::AppHandle, current: bool) -> Result<(), String> {
        let state = app.state::<AppState>();
        let options = hexdesk_net::Options {
            timeout: Some(BROWSE_TIMEOUT),
            ..hexdesk_net::Options::default()
        };
        let answer = crate::app::net::client()
            .send_with(&(self.request)(), &options)
            .map_err(|error| error.to_string())
            .and_then(|response| {
                if response.is_success() {
                    Ok(response.body)
                } else {
                    Err(format!("{}: HTTP {}", self.name, response.status))
                }
            })
            .and_then(|body| match (self.read)(&body, clock::now_millis()) {
                Ok(data) => Ok((data, body)),
                Err(error) => {
                    reject(self.name, &error, body.len());
                    Err(error.to_string())
                }
            });
        let (data, body) = match answer {
            Ok(answer) => answer,
            Err(error) => return failed(&state, self.name, current, error),
        };
        provenance::record_live(self.name, &body);
        let path = crate::app::paths::cache_dir().join(self.file);
        if let Err(error) = hexdesk_persist::atomic_write(&path, &body) {
            warn!(target: "hexdesk::worldstate", source = self.name, %error, "Source could not be stored");
        }
        (self.publish)(&state.worldstate, data);
        set_status(&state, self.name, Source::Refreshed, None);
        let _ = app.emit(events::WORLDSTATE_UPDATED, ());
        Ok(())
    }
}

/// Once the bounty cycle has ended: fetches the next one. While one runs
/// nothing is requested, unless `force` asks for it. On a failure the cards
/// keep their reset time from the worldstate.
pub(crate) fn refresh_bounty_cycle(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let cycle = app.state::<AppState>().worldstate.cycle();
    let current = cycle.is_some_and(|cycle| cycle.is_current(clock::now_millis()));
    if current && !force {
        return Ok(());
    }
    BrowseSource {
        name: "bounty-cycle",
        request: hexdesk_worldstate::api::bounty_cycle,
        file: CYCLE_FILE,
        read: BountyCycle::from_answer,
        publish: Worldstate::publish_cycle,
    }
    .refresh(app, current)
}

/// Once the stored schedule of the Steel Path Incursions lacks today: fetches
/// it again. Otherwise nothing is requested, unless `force` asks for it.
pub(crate) fn refresh_incursions(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let incursions = app.state::<AppState>().worldstate.incursions();
    let current = incursions.is_some_and(|incursions| incursions.covers(clock::now_millis()));
    if current && !force {
        return Ok(());
    }
    BrowseSource {
        name: "incursions",
        request: hexdesk_worldstate::api::incursions,
        file: INCURSIONS_FILE,
        read: Incursions::from_answer,
        publish: Worldstate::publish_incursions,
    }
    .refresh(app, current)
}

/// Once the stored schedule of the arbitrations is a day old or lacks the
/// current hour: fetches it again. Otherwise nothing is requested, unless
/// `force` asks for it.
pub(crate) fn refresh_arbitrations(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let arbitrations = app.state::<AppState>().worldstate.arbitrations();
    let current = arbitrations.is_some_and(|hours| hours.covers(clock::now_millis()));
    let fresh = std::fs::metadata(crate::app::paths::cache_dir().join(ARBITRATIONS_FILE))
        .and_then(|file| file.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < ARBITRATIONS_AGE));
    if current && fresh && !force {
        return Ok(());
    }
    BrowseSource {
        name: "arbitrations",
        request: hexdesk_worldstate::api::arbitrations,
        file: ARBITRATIONS_FILE,
        read: Arbitrations::from_answer,
        publish: Worldstate::publish_arbitrations,
    }
    .refresh(app, current)
}

/// Every 30 minutes: fetches the Steam news and publishes it.
pub(crate) fn refresh_news(app: &tauri::AppHandle, _force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let had_data = state.worldstate.news().is_some();
    let answer = match get_json::<Value>(&hexdesk_worldstate::api::news().url, NEWS_TIMEOUT) {
        Ok((answer, body)) => match check_news(&answer) {
            Ok(()) => {
                provenance::record_live("news", &body);
                answer
            }
            Err(e) => {
                reject("news", &e, body.len());
                return failed(&state, "news", had_data, e.to_string());
            }
        },
        Err(e) => return failed(&state, "news", had_data, e),
    };
    let news = Value::from(hexdesk_worldstate::parse_news(&answer));
    state.worldstate.publish_news(news);
    set_status(&state, "news", Source::Refreshed, None);
    let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    Ok(())
}

/// Fetches one names file when it changed and stores it with its ETag.
/// Returns whether a new copy was stored. Without `have_all`, some names are
/// missing, so the file is fetched whole.
fn fetch_names_file(
    dir: &Path,
    file: &NamesFile,
    url: &str,
    force: bool,
    have_all: bool,
) -> Result<bool, String> {
    let etag_path = dir.join(file.etag);
    let stored_etag = std::fs::read_to_string(&etag_path).ok();
    let send_etag = if force || !have_all {
        None
    } else {
        stored_etag.as_deref()
    };
    let (body, etag) = match get_conditional(url, send_etag)? {
        Fetched::NotModified => return Ok(false),
        Fetched::New(body, etag) => (body, etag),
    };
    if let Err(e) = check_names(file.kind, &body) {
        reject(file.label, &e, body.len());
        return Err(format!("the {} answer is refused: {e}", file.label));
    }
    hexdesk_persist::atomic_write(&dir.join(file.body), body.as_bytes())
        .map_err(|e| format!("the {} could not be stored: {e}", file.label))?;
    provenance::record_stored(
        &format!("worldstate-names/{}", file.label),
        &body,
        etag.as_deref(),
    );
    match etag {
        Some(tag) => {
            let _ = hexdesk_persist::atomic_write(&etag_path, tag.as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(&etag_path);
        }
    }
    Ok(true)
}

/// Daily: fetches the language and node names when they changed, stores them
/// and publishes them. A failure is retried through the task's backoff, so
/// missing names are fetched again within minutes.
pub(crate) fn refresh_names(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::app::paths::cache_dir();
    let have_all = !state.worldstate.names().is_incomplete();
    let languages = fetch_names_file(
        &dir,
        &LANGUAGES,
        &hexdesk_worldstate::api::languages().url,
        force,
        have_all,
    );
    let nodes = fetch_names_file(
        &dir,
        &SOL_NODES,
        &hexdesk_worldstate::api::sol_nodes().url,
        force,
        have_all,
    );
    let changed = matches!(languages, Ok(true)) || matches!(nodes, Ok(true));
    if changed {
        state.worldstate.publish_names(stored_names(&dir));
        let _ = app.emit(events::WORLDSTATE_UPDATED, ());
    }
    if let Err(e) = languages.and(nodes) {
        let have_any = !state.worldstate.names().is_incomplete();
        return failed(&state, "worldstate-names", have_any, e);
    }
    let source = if changed {
        Source::Refreshed
    } else {
        Source::Fresh
    };
    set_status(&state, "worldstate-names", source, None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_name_nodes_without_the_network() {
        let dir = std::env::temp_dir().join("hexdesk-worldstate-names");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(LANGUAGES.body),
            r#"{ "/Lotus/Language/Events/Example": { "value": "Example Event" } }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join(SOL_NODES.body),
            r#"{ "SolNode1": { "value": "Galatea (Neptune)", "enemy": "Corpus", "type": "Capture" } }"#,
        )
        .unwrap();

        let names = stored_names(&dir);
        assert!(!names.is_incomplete());
        assert_eq!(names.node_name("SolNode1"), "Galatea (Neptune)");
        assert_eq!(
            names.text("/Lotus/Language/Events/Example"),
            "Example Event"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trader_offers_are_stored_and_survive_a_restart() {
        let dir = std::env::temp_dir().join("hexdesk-worldstate-traders");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let date = |ms: i64| serde_json::json!({ "$date": { "$numberLong": ms.to_string() } });
        let raw = serde_json::json!({
            "Time": 1_800_000_000,
            "VoidTraders": [{
                "Activation": date(1_000), "Expiry": date(2_000), "Node": "MercuryHUB",
                "Manifest": [{ "ItemType": "/Lotus/StoreItems/A", "PrimePrice": 100, "RegularPrice": 50_000 }],
            }],
        });

        let first = Worldstate::load(&dir);
        assert!(first.traders().baro.is_none());
        first.remember_traders(&raw, &dir);
        assert!(first.traders().baro.is_some());

        let away = serde_json::json!({ "Time": 1_800_000_055, "VoidTraders": [] });
        first.remember_traders(&away, &dir);
        let restarted = Worldstate::load(&dir);
        assert_eq!(restarted.traders(), first.traders());

        std::fs::write(dir.join(TRADERS_FILE), "{ broken").unwrap();
        assert!(Worldstate::load(&dir).traders().baro.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_names_files_leave_the_names_incomplete() {
        let dir = std::env::temp_dir().join("hexdesk-worldstate-no-names");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(stored_names(&dir).is_incomplete());
    }
}

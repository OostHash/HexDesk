//! Where the data in use came from: the hash, size, ETag and fetch time of
//! each body that passed its checks, for the diagnostics export.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::warn;

const FILE: &str = "provenance.json";

/// One accepted body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    sha256: String,
    bytes: usize,
    etag: Option<String>,
    /// Unix seconds.
    fetched_at: u64,
}

impl Record {
    fn of(body: &[u8], etag: Option<&str>, now: u64) -> Record {
        Record {
            sha256: Sha256::digest(body)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            bytes: body.len(),
            etag: etag.map(str::to_string),
            fetched_at: now,
        }
    }
}

struct Records {
    path: PathBuf,
    /// Bodies that are kept on disk, so their records are too.
    stored: BTreeMap<String, Record>,
    /// Bodies that live only in memory.
    live: BTreeMap<String, Record>,
}

impl Records {
    /// The records kept in `cache_dir`; none when there are none.
    fn load(cache_dir: &Path) -> Records {
        let path = cache_dir.join(FILE);
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Records {
            path,
            stored,
            live: BTreeMap::new(),
        }
    }

    fn store(&mut self, source: &str, record: Record) {
        self.stored.insert(source.to_string(), record);
        let written = serde_json::to_vec(&self.stored)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                hexdesk_persist::atomic_write(&self.path, &bytes).map_err(|error| error.to_string())
            });
        if let Err(error) = written {
            warn!("cannot store the data provenance: {error}");
        }
    }

    fn export(&self) -> serde_json::Value {
        let all: BTreeMap<&String, &Record> = self.stored.iter().chain(&self.live).collect();
        serde_json::to_value(all).unwrap_or_default()
    }
}

fn records() -> MutexGuard<'static, Records> {
    static RECORDS: OnceLock<Mutex<Records>> = OnceLock::new();
    RECORDS
        .get_or_init(|| Mutex::new(Records::load(&crate::app::paths::cache_dir())))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// Records a body that was accepted and stored.
pub(crate) fn record_stored(source: &str, body: &str, etag: Option<&str>) {
    let record = Record::of(body.as_bytes(), etag, crate::app::clock::now_unix());
    records().store(source, record);
}

/// Records a body that was accepted and is kept in memory only.
pub(crate) fn record_live(source: &str, body: &[u8]) {
    let record = Record::of(body, None, crate::app::clock::now_unix());
    records().live.insert(source.to_string(), record);
}

/// Every record by source.
pub(crate) fn export() -> serde_json::Value {
    records().export()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_holds_the_hash_size_etag_and_time_of_a_body() {
        let record = Record::of(b"abc", Some("\"v1\""), 1_764_000_000);
        assert_eq!(
            record.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(record.bytes, 3);
        assert_eq!(record.etag.as_deref(), Some("\"v1\""));
        assert_eq!(record.fetched_at, 1_764_000_000);
    }

    #[test]
    fn stored_records_survive_a_restart_and_live_ones_do_not() {
        let dir = std::env::temp_dir().join(format!("hexdesk-provenance-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut records = Records::load(&dir);
        records.store("catalogue/Mods", Record::of(b"a", None, 1));
        records.store("catalogue/Mods", Record::of(b"b", None, 2));
        records
            .live
            .insert("worldstate".into(), Record::of(b"c", None, 3));
        let exported = records.export();
        assert_eq!(exported["catalogue/Mods"]["fetched_at"], 2);
        assert_eq!(exported["worldstate"]["fetched_at"], 3);

        let reloaded = Records::load(&dir);
        assert_eq!(reloaded.stored, records.stored);
        assert!(reloaded.live.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

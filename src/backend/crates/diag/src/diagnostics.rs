//! The one-click diagnostics export and cleanup of debug output left by
//! earlier versions.

use std::path::{Path, PathBuf};

use crate::{info, Bundle, DiagError, Kind, Source};

/// File-name prefix of an exported diagnostics zip.
pub const FILE_PREFIX: &str = "hexdesk-diagnostics-";

const README: &str = "HexDesk diagnostics export

What is in this zip:
- system.json    HexDesk version and build, OS, architecture, whether HexDesk
                 runs as administrator, locale, WebView2 version, monitors,
                 installed Windows OCR languages, whether Warframe is running.
- sources.json   For each downloaded dataset in use: its SHA-256, size, ETag and
                 when it was fetched.
- settings.json  Your HexDesk settings.
- recent.jsonl   The most recent log entries of this session, one per line.
- logs/          The HexDesk log files of the last days.

HexDesk attempts to replace known passwords, tokens, e-mail addresses and
player names with [redacted]. Automatic redaction can miss sensitive
information, so review these files before sharing them. Your Windows user
folder is shown as %USERPROFILE%.
";

/// Which parts go into the diagnostics zip. The user picks them before
/// exporting; a missing field counts as included.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportParts {
    /// `system.json`: app version, OS, monitors, locale, WebView2, OCR languages;
    /// and `sources.json`: which downloaded data is in use.
    pub system: bool,
    /// `settings.json`, the settings file as stored (secrets are redacted).
    pub settings: bool,
    /// `recent.jsonl`, the activity console entries.
    pub activity: bool,
    /// The log files under `logs/`.
    pub logs: bool,
}

impl Default for ExportParts {
    fn default() -> Self {
        Self {
            system: true,
            settings: true,
            activity: true,
            logs: true,
        }
    }
}

/// Everything the application collects for one export. The crate writes the
/// zip and removes nothing else.
pub struct ExportRequest {
    pub parts: ExportParts,
    /// Where the zip is written.
    pub output_dir: PathBuf,
    /// Folder holding the HexDesk log files.
    pub logs_dir: PathBuf,
    /// `system.json`, when the system part is requested.
    pub system: Option<serde_json::Value>,
    /// `sources.json`, when the system part is requested.
    pub sources: Option<serde_json::Value>,
    /// `settings.json`, when the settings part is requested.
    pub settings: Option<serde_json::Value>,
}

/// Writes the diagnostics zip and returns its full path.
pub fn export(request: ExportRequest) -> Result<PathBuf, DiagError> {
    let ExportRequest {
        parts,
        output_dir,
        logs_dir,
        system,
        sources,
        settings,
    } = request;
    // Pending repeat counts belong in the exported logs.
    crate::flush();
    std::fs::create_dir_all(&output_dir).map_err(|e| {
        DiagError::new(
            Source::App,
            Kind::Io,
            "Diagnostics export failed: the folder could not be created",
        )
        .with("path", output_dir.display())
        .caused_by(&e)
        .log()
    })?;
    let path = output_dir.join(format!(
        "{FILE_PREFIX}{}.zip",
        jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S")
    ));

    let mut bundle = Bundle::new();
    bundle.add_text("README.txt", README);
    if parts.system {
        if let Some(system) = system {
            bundle.add_json("system.json", system);
        }
        if let Some(sources) = sources {
            bundle.add_json("sources.json", sources);
        }
    }
    if parts.settings {
        if let Some(settings) = settings {
            bundle.add_json("settings.json", settings);
        }
    }
    if parts.activity {
        bundle.add_entries("recent.jsonl", &crate::recent(usize::MAX));
    }
    let mut skipped = 0usize;
    let logs = if parts.logs {
        log_files(&logs_dir)
    } else {
        Vec::new()
    };
    for log in logs {
        let name = format!(
            "logs/{}",
            log.file_name().unwrap_or_default().to_string_lossy()
        );
        if bundle.add_log_file(&name, &log).is_err() {
            skipped += 1;
        }
    }

    let files = bundle.names().len();
    bundle.write_to(&path).map_err(DiagError::log)?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    info!(
        app,
        path = %path.display(),
        files,
        unreadable_logs = skipped,
        bytes,
        system = parts.system,
        settings = parts.settings,
        activity = parts.activity,
        logs = parts.logs,
        "Diagnostics exported"
    );
    Ok(path)
}

/// Whether `path` is a file name this module writes.
pub fn is_export_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(FILE_PREFIX) && name.ends_with(".zip"))
}

/// The HexDesk log files in `dir`, oldest first.
fn log_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| {
                                name.starts_with("hexdesk") && name.ends_with(".log")
                            })
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// Debug output of earlier versions: folders under the cache directory and
/// files in the temporary folder. Some of it holds account snapshots, memory
/// dumps, screenshots and player names, so it is removed at startup.
const OLD_DEBUG_DIRS: &[&str] = &["Debugging"];
const OLD_DEBUG_FILES: &[&str] = &[
    "scan_log.txt",
    "inventory_changes.txt",
    "inventory_hints.json",
    "mod_hints.json",
];
const OLD_TEMP_DIRS: &[&str] = &["hexdesk/diagnostics"];
const OLD_TEMP_FILES: &[&str] = &[
    "hexdesk_overlay_session.txt",
    "hexdesk_riven_session.txt",
    "hexdesk_last_reward.txt",
    "hexdesk_reward_debug.txt",
    "hexdesk_mem_relic_debug.log",
    "hexdesk_capture_debug.bmp",
];

/// Removes the debug output earlier versions left behind and logs what went.
/// Only paths HexDesk itself created are touched.
pub fn remove_old_debug_files(cache_dir: &Path, temp_dir: &Path) {
    let targets = OLD_DEBUG_DIRS
        .iter()
        .map(|dir| (cache_dir.join(dir), true))
        .chain(
            OLD_DEBUG_FILES
                .iter()
                .map(|file| (cache_dir.join(file), false)),
        )
        .chain(OLD_TEMP_DIRS.iter().map(|dir| (temp_dir.join(dir), true)))
        .chain(
            OLD_TEMP_FILES
                .iter()
                .map(|file| (temp_dir.join(file), false)),
        );
    let mut removed = Vec::new();
    for (path, is_dir) in targets {
        if !path.exists() {
            continue;
        }
        let result = if is_dir {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        match result {
            Ok(()) => removed.push(path.display().to_string()),
            Err(e) => {
                let _ = DiagError::new(
                    Source::App,
                    Kind::Io,
                    "Old debug output of an earlier version could not be removed",
                )
                .with("path", path.display())
                .caused_by(&e)
                .log();
            }
        }
    }
    if !removed.is_empty() {
        info!(
            app,
            count = removed.len(),
            removed = %removed.join(", "),
            "Removed debug output of an earlier version"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_parts_left_out_of_the_request_are_included() {
        let parts: ExportParts = serde_json::from_str(r#"{"system":false,"logs":false}"#).unwrap();
        assert!(!parts.system && parts.settings && parts.activity && !parts.logs);
        let all = ExportParts::default();
        assert!(all.system && all.settings && all.activity && all.logs);
    }

    #[test]
    fn only_hexdesk_log_files_are_collected_in_order() {
        let dir = std::env::temp_dir().join(format!("hexdesk-logs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "hexdesk.2026-11-18.log",
            "hexdesk.2026-11-17.log",
            "other.log",
            "hexdesk.txt",
        ] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let names: Vec<String> = log_files(&dir)
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["hexdesk.2026-11-17.log", "hexdesk.2026-11-18.log"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn old_debug_output_is_removed_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("hexdesk-old-debug-{}", std::process::id()));
        let cache = root.join("cache");
        let temp = root.join("temp");
        std::fs::create_dir_all(cache.join("Debugging").join("Inventory Snapshots")).unwrap();
        std::fs::write(cache.join("Debugging/Inventory Snapshots/blob.txt"), "x").unwrap();
        std::fs::write(cache.join("inventory_changes.txt"), "x").unwrap();
        std::fs::write(cache.join("catalogue.json"), "keep").unwrap();
        std::fs::create_dir_all(temp.join("hexdesk").join("diagnostics").join("run")).unwrap();
        std::fs::write(temp.join("hexdesk_overlay_session.txt"), "x").unwrap();
        std::fs::write(temp.join("hexdesk_factory_reset"), "keep").unwrap();

        remove_old_debug_files(&cache, &temp);

        assert!(!cache.join("Debugging").exists());
        assert!(!cache.join("inventory_changes.txt").exists());
        assert!(!temp.join("hexdesk").join("diagnostics").exists());
        assert!(!temp.join("hexdesk_overlay_session.txt").exists());
        assert!(cache.join("catalogue.json").exists());
        assert!(temp.join("hexdesk_factory_reset").exists());
        // A second start finds nothing to do.
        remove_old_debug_files(&cache, &temp);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

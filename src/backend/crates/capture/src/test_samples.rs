//! Diagnostic test samples on disk, under `testing/` in the state folder.
//!
//! `pending/visit-<id>/` holds what screen reads saved for one tracker visit.
//! A reported flow moves its visit folders to `runs/run-<id>/flow-<id>-<kind>/`.
//! A report collects all of `runs/` flat, with `flows.json` and the sample
//! files, and removes it once the archive is written.
//!
//! Every sample file is named after the overlay that read it (`pick-`,
//! `reward-`, `riven-`), then its time, so a report sorts by overlay and,
//! within one, by time. `flows.json` in the zip says which files belong to
//! which reported flow.
//!
//! Screen reads save from their own threads. Every save holds [`SAVING`]
//! while it checks and writes, so stopping a visit or removing all data never
//! races a save that is still writing.
//!
//! A black capture, or one that shows the same screen as the last capture
//! saved under the same name, is left out with its OCR result: screen reads
//! repeat several times a second, and a report full of copies of one screen
//! is harder to review and much larger.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::thumbnail::Thumbnail;

/// A visit whose screen reads are saved, with the last capture saved under
/// each file name prefix.
struct Saving {
    visit: u64,
    last: Vec<(String, Thumbnail)>,
}

/// The visits whose screen reads are saved.
static SAVING: Mutex<Vec<Saving>> = Mutex::new(Vec::new());
static FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn saving() -> MutexGuard<'static, Vec<Saving>> {
    SAVING.lock().unwrap_or_else(|error| error.into_inner())
}

/// Why a capture is not saved, or `None` to save it.
fn skip_reason(last: Option<&Thumbnail>, capture: Option<&Thumbnail>) -> Option<&'static str> {
    let capture = capture?;
    if capture.is_black() {
        Some("black capture")
    } else if last.is_some_and(|last| last.same_screen(capture)) {
        Some("same screen as the previous capture")
    } else {
        None
    }
}

/// Test samples and reported flows below one `testing` folder.
pub struct TestSamples {
    root: PathBuf,
}

impl TestSamples {
    pub fn new(root: PathBuf) -> TestSamples {
        TestSamples { root }
    }

    fn pending_dir(&self) -> PathBuf {
        self.root.join("pending")
    }

    fn runs_dir(&self) -> PathBuf {
        self.root.join("runs")
    }

    fn run_dir(&self, run: u64) -> PathBuf {
        self.runs_dir().join(format!("run-{run}"))
    }

    fn visit_dir(&self, visit: u64) -> PathBuf {
        self.pending_dir().join(format!("visit-{visit}"))
    }

    /// Where reports go when Downloads is unavailable.
    pub fn reports_dir(&self) -> PathBuf {
        self.root.join("reports")
    }

    /// Removes pending samples left unanswered by an earlier session.
    pub fn start_session(&self) {
        let pending = self.pending_dir();
        if pending.exists() {
            let _ = std::fs::remove_dir_all(pending);
        }
    }

    /// Whether screen reads of `visit` are saved.
    pub fn capturing(&self, visit: u64) -> bool {
        saving().iter().any(|saving| saving.visit == visit)
    }

    /// Starts saving screen reads for `visit`.
    pub fn begin(&self, visit: u64) {
        let mut saving = saving();
        if !saving.iter().any(|saving| saving.visit == visit) {
            saving.push(Saving {
                visit,
                last: Vec::new(),
            });
        }
    }

    /// Stops saving screen reads for `visits`; what was saved stays.
    pub fn stop(&self, visits: &[u64]) {
        saving().retain(|saving| !visits.contains(&saving.visit));
    }

    /// Whether anything was saved for `visits`.
    pub fn has_samples(&self, visits: &[u64]) -> bool {
        visits.iter().any(|visit| {
            std::fs::read_dir(self.visit_dir(*visit))
                .ok()
                .is_some_and(|mut entries| entries.next().is_some())
        })
    }

    /// Removes the samples of `visits`.
    pub fn discard(&self, visits: &[u64]) {
        self.stop(visits);
        for visit in visits {
            let path = self.visit_dir(*visit);
            if path.exists() {
                let _ = std::fs::remove_dir_all(path);
            }
        }
    }

    /// Moves the samples of one flow to the reported flows of `run`.
    pub fn keep(&self, run: u64, flow_id: u64, kind: &str, visits: &[u64]) -> Result<(), String> {
        self.stop(visits);
        let destination = self.run_dir(run).join(format!("flow-{flow_id}-{kind}"));
        std::fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
        let description = serde_json::to_vec_pretty(&serde_json::json!({
            "flow": flow_id,
            "kind": kind,
            "visits": visits,
        }))
        .map_err(|error| error.to_string())?;
        std::fs::write(destination.join("flow.json"), description)
            .map_err(|error| error.to_string())?;
        for visit in visits {
            let source = self.visit_dir(*visit);
            if source.exists() {
                std::fs::rename(&source, destination.join(format!("visit-{visit}")))
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }

    /// How many reported flows wait for a report, including those an earlier
    /// session left.
    pub fn kept(&self) -> usize {
        kept_in(&self.runs_dir())
    }

    /// Collects every reported flow for a report, without removing it.
    pub fn take_report(&self) -> Result<TestReport, String> {
        let report = flat_report(&self.runs_dir())?;
        let files = report
            .files
            .into_iter()
            .map(|(name, path)| {
                std::fs::read(&path)
                    .map(|bytes| (name, bytes))
                    .map_err(|error| error.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TestReport {
            flows: report.flows,
            files,
        })
    }

    /// Removes every reported flow; pending samples stay.
    pub fn discard_reports(&self) -> Result<(), String> {
        let runs = self.runs_dir();
        if runs.exists() {
            std::fs::remove_dir_all(runs).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Removes every pending sample and every reported flow.
    pub fn remove_all(&self) -> Result<(), String> {
        saving().clear();
        if self.root.exists() {
            std::fs::remove_dir_all(&self.root).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Saves pixels and their structured OCR result for `visit`.
    pub fn save_read(&self, visit: u64, prefix: &str, bmp: &[u8], read: &crate::TextRead) {
        self.save(visit, prefix, bmp, Some(read.to_json().as_bytes()));
    }

    /// Saves pixels and a caller-provided JSON OCR result for `visit`.
    pub fn save_json(&self, visit: u64, prefix: &str, bmp: &[u8], json: &[u8]) {
        self.save(visit, prefix, bmp, Some(json));
    }

    /// Saves the overlay window separately from the game capture.
    pub fn save_overlay_window(&self, visit: u64, prefix: &str, bmp: &[u8]) {
        self.save(visit, &format!("{prefix}-screenshot"), bmp, None);
    }

    fn save(&self, visit: u64, prefix: &str, bmp: &[u8], json: Option<&[u8]>) {
        let mut saving = saving();
        let Some(entry) = saving.iter_mut().find(|saving| saving.visit == visit) else {
            return;
        };
        let capture = Thumbnail::from_bmp(bmp);
        let last = entry
            .last
            .iter()
            .find(|(name, _)| name == prefix)
            .map(|(_, thumbnail)| thumbnail);
        if let Some(reason) = skip_reason(last, capture.as_ref()) {
            drop(saving);
            tracing::debug!(target: "hexdesk::overlay", visit, prefix, reason, "Test sample not saved");
            return;
        }
        if let Some(capture) = capture {
            entry.last.retain(|(name, _)| name != prefix);
            entry.last.push((prefix.to_string(), capture));
        }
        let mut files = vec![("bmp", bmp)];
        files.extend(json.map(|json| ("json", json)));
        let dir = self.visit_dir(visit);
        let sequence = FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let stem = format!(
            "{prefix}-{}-{sequence}",
            jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S-%3f")
        );
        let result = std::fs::create_dir_all(&dir).and_then(|()| {
            files.iter().try_for_each(|(extension, bytes)| {
                std::fs::write(dir.join(format!("{stem}.{extension}")), bytes)
            })
        });
        drop(saving);
        if let Err(error) = result {
            tracing::debug!(
                target: "hexdesk::overlay",
                visit,
                reason = %error,
                "Pending test sample could not be saved"
            );
        }
    }
}

/// The collected files of one test report, ready to be written as a zip.
pub struct TestReport {
    /// One entry per reported flow, with its run and files.
    pub flows: Vec<serde_json::Value>,
    /// Name in the report and bytes of every sample file.
    pub files: Vec<(String, Vec<u8>)>,
}

impl TestReport {
    /// Text that explains the report to whoever reviews it.
    pub const README: &'static str = "HexDesk opt-in screen-reading test report. This archive contains only screens marked wrong. Game captures and HexDesk overlay windows are separate files. Each file starts with the overlay that read it (pick, reward, riven); flows.json lists which files were answered together. It is not uploaded automatically.\n";
}

/// Counts the reported flows in the run folders under `runs` and removes run
/// folders without any.
fn kept_in(runs: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(runs) else {
        return 0;
    };
    let mut kept = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_run = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("run-"))
            .is_some_and(|id| id.parse::<u64>().is_ok());
        if !is_run {
            continue;
        }
        let flows = std::fs::read_dir(&path).map_or(0, |flows| {
            flows.flatten().filter(|flow| flow.path().is_dir()).count()
        });
        if flows == 0 {
            let _ = std::fs::remove_dir_all(&path);
        }
        kept += flows;
    }
    kept
}

/// The reported flows under `runs`, laid out for a zip without folders.
struct FlatReport {
    /// One entry per reported flow: its `flow.json` with its run and files.
    flows: Vec<serde_json::Value>,
    /// Name in the zip and path on disk of every sample file.
    files: Vec<(String, PathBuf)>,
}

fn flat_report(runs: &Path) -> Result<FlatReport, String> {
    let mut report = FlatReport {
        flows: Vec::new(),
        files: Vec::new(),
    };
    let mut names = std::collections::BTreeSet::new();
    for run in sorted_entries(runs, true)? {
        let run_id = run
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("run-"))
            .and_then(|id| id.parse::<u64>().ok());
        let Some(run_id) = run_id else {
            continue;
        };
        for flow in sorted_entries(&run, true)? {
            let mut description = std::fs::read(flow.join("flow.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .filter(serde_json::Value::is_object)
                .unwrap_or_else(|| serde_json::json!({}));
            let mut files = Vec::new();
            for visit in sorted_entries(&flow, true)? {
                for path in sorted_entries(&visit, false)? {
                    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                        continue;
                    };
                    // Sample names restart with every app session, so two
                    // sessions can repeat one; their runs always differ.
                    let name = match name.rsplit_once('.') {
                        Some((stem, extension)) if names.contains(name) => {
                            format!("{stem}-run-{run_id}.{extension}")
                        }
                        _ => name.to_string(),
                    };
                    names.insert(name.clone());
                    files.push(name.clone());
                    report.files.push((name, path));
                }
            }
            description["run"] = serde_json::json!(run_id);
            description["files"] = serde_json::json!(files);
            report.flows.push(description);
        }
    }
    Ok(report)
}

/// The folders (`dirs`) or files in `dir`, sorted by name.
fn sorted_entries(dir: &Path, dirs: bool) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir).map_err(|error| error.to_string())?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        let wanted = if dirs { path.is_dir() } else { path.is_file() };
        if wanted {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::{flat_report, kept_in, skip_reason};
    use crate::thumbnail::Thumbnail;

    fn thumbnail(value: u8) -> Thumbnail {
        let bgra = vec![value; 64 * 36 * 4];
        Thumbnail::from_bmp(&crate::bgra_to_bmp(&bgra, 64, 36)).expect("a capture bmp")
    }

    #[test]
    fn black_and_repeated_captures_are_skipped() {
        let screen = thumbnail(120);
        assert_eq!(skip_reason(None, Some(&screen)), None);
        assert_eq!(
            skip_reason(None, Some(&thumbnail(0))),
            Some("black capture")
        );
        assert_eq!(
            skip_reason(Some(&screen), Some(&thumbnail(121))),
            Some("same screen as the previous capture")
        );
        assert_eq!(skip_reason(Some(&screen), Some(&thumbnail(200))), None);
        assert_eq!(
            skip_reason(Some(&screen), None),
            None,
            "unreadable images are kept"
        );
    }

    #[test]
    fn kept_flows_are_counted_and_empty_runs_removed() {
        let runs = std::env::temp_dir().join(format!("hexdesk-kept-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&runs);
        std::fs::create_dir_all(runs.join("run-7/flow-1-reward")).expect("scratch is writable");
        std::fs::create_dir_all(runs.join("run-7/flow-2-riven")).expect("scratch is writable");
        std::fs::create_dir_all(runs.join("run-8/flow-3-riven")).expect("scratch is writable");
        std::fs::create_dir_all(runs.join("run-9")).expect("scratch is writable");
        std::fs::create_dir_all(runs.join("notes/flow-4-riven")).expect("scratch is writable");

        assert_eq!(kept_in(&runs), 3);
        assert!(!runs.join("run-9").exists());
        assert!(runs.join("notes").exists());
        let _ = std::fs::remove_dir_all(runs);
    }

    #[test]
    fn a_report_is_flat_and_lists_the_files_of_each_flow() {
        let runs = std::env::temp_dir().join(format!("hexdesk-flat-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&runs);
        let write = |path: std::path::PathBuf, bytes: &[u8]| {
            std::fs::create_dir_all(path.parent().expect("a file in a folder"))
                .expect("scratch is writable");
            std::fs::write(path, bytes).expect("scratch is writable");
        };
        let flow = runs.join("run-7/flow-1-reward");
        write(flow.join("flow.json"), br#"{"flow":1,"kind":"reward"}"#);
        write(flow.join("visit-1/pick-a-1.bmp"), b"");
        write(flow.join("visit-2/reward-b-2.bmp"), b"");
        write(runs.join("run-8/flow-1-riven/visit-1/pick-a-1.bmp"), b"");

        let report = flat_report(&runs).expect("scratch is readable");
        let names: Vec<_> = report.files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["pick-a-1.bmp", "reward-b-2.bmp", "pick-a-1-run-8.bmp"]
        );
        assert_eq!(report.flows[0]["run"], 7);
        assert_eq!(report.flows[0]["kind"], "reward");
        assert_eq!(
            report.flows[0]["files"],
            serde_json::json!(["pick-a-1.bmp", "reward-b-2.bmp"])
        );
        assert_eq!(
            report.flows[1]["files"],
            serde_json::json!(["pick-a-1-run-8.bmp"])
        );
        let _ = std::fs::remove_dir_all(runs);
    }
}

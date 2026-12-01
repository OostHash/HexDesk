//! Adapts process memory to the account-blob scanner.

use hexdesk_blob::{read_cached_blob, scan_regions, BlobRead, BlobScanReport, RegionSource};
use hexdesk_diag::{debug, info, DiagError, Kind, OptionExt, Source};
use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub(crate) struct PendingRecipe {
    pub unique_name: String,
    /// Unix timestamp in milliseconds when the craft completes.
    pub completion_ms: i64,
}

/// Returns `true`, `false` or `unknown` for the process elevation state.
pub(crate) fn elevated_text() -> &'static str {
    use hexdesk_platform::{Platform, ProcessAccess};
    match Platform::is_elevated() {
        Some(true) => "true",
        Some(false) => "false",
        None => "unknown",
    }
}

pub(crate) fn find_warframe_pid() -> Option<u32> {
    use hexdesk_platform::{Platform, ProcessAccess};
    Platform::find_warframe_pid()
}

struct ProcessRegionSource(hexdesk_platform::process_regions::ProcessRegions);

impl ProcessRegionSource {
    fn open(
        pid: u32,
        min_region: usize,
        read_cap: usize,
        chunk: usize,
        filter: Option<hexdesk_platform::process_regions::RegionFilter>,
    ) -> Result<Self, String> {
        use hexdesk_platform::{Platform, ProcessAccess};
        let handle = Platform::open_process(pid)?;
        Ok(Self(
            hexdesk_platform::process_regions::ProcessRegions::new(
                handle, min_region, read_cap, chunk, None, filter,
            ),
        ))
    }

    fn stats(&self) -> hexdesk_platform::process_regions::RegionStats {
        self.0.stats()
    }
}

impl RegionSource for ProcessRegionSource {
    fn next_region(&mut self) -> Option<(usize, &[u8])> {
        self.0.next_region()
    }

    fn is_readable(&self, addr: usize) -> bool {
        self.0.is_readable(addr)
    }

    fn read_at(&self, addr: usize, max_len: usize) -> Option<(usize, Vec<u8>)> {
        self.0.read_at(addr, max_len)
    }
}

static LAST_BLOB_REGION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const MIN_REGION: usize = 64_000;
const MAX_READ: usize = 64 * 1024 * 1024;
const MAX_BLOB_BYTES: usize = 20 * 1024 * 1024;

/// Clears the cached process address after the game process changes.
pub(crate) fn reset_last_blob_region() {
    LAST_BLOB_REGION.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// Reads the account blob from the game process and publishes the selected copy.
pub(crate) fn capture_all_blobs(
    blob_tx: std::sync::mpsc::Sender<BlobRead>,
) -> Result<(), DiagError> {
    let pid = find_warframe_pid().or_diag(
        Source::Scanner,
        Kind::NotFound,
        "Warframe process not found",
    )?;
    debug!(scanner, pid, "Reading Warframe memory");
    let mut source = ProcessRegionSource::open(
        pid,
        MIN_REGION,
        MAX_READ,
        MAX_BLOB_BYTES,
        Some(Box::new(|region| {
            // Executable and file-backed mappings contain static strings that
            // look like inventory markers but cannot contain the live account.
            !region.is_executable && region.backing != hexdesk_platform::RegionBacking::File
        })),
    )
    .map_err(|error| {
        DiagError::new(
            Source::Scanner,
            Kind::Denied,
            "Warframe memory could not be opened",
        )
        .with("pid", pid)
        .with("hexdesk_elevated", elevated_text())
        .caused_by_text(error)
    })?;

    let cached_addr = LAST_BLOB_REGION.load(std::sync::atomic::Ordering::Relaxed) as usize;
    if cached_addr != 0 {
        if let Some(read) = read_cached_blob(&source, cached_addr, MAX_BLOB_BYTES) {
            let counts = read.item_counts();
            info!(
                scanner,
                addr = format_args!("0x{cached_addr:012x}"),
                sections = counts.sections,
                unique = counts.unique,
                stackable = counts.stackable,
                "Account blob found at the cached address"
            );
            blob_tx.send(read).ok();
            return Ok(());
        }
    }

    let scan = scan_regions(&mut source, MAX_BLOB_BYTES);
    let stats = source.stats();
    debug!(
        scanner,
        regions_read = scan.report.regions_read,
        regions_skipped = stats.regions_skipped,
        starts_found = scan.report.starts_found,
        candidates = scan.report.candidates,
        bytes_mb = scan.report.bytes_read / 1_000_000,
        search_ms = scan.report.search_ms,
        vquery_ms = stats.enumerate_ms as u64,
        read_ms = stats.read_ms as u64,
        "Memory walk done"
    );

    if let Some(selected) = scan.selected {
        LAST_BLOB_REGION.store(
            selected.address as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
        let counts = selected.read.item_counts();
        info!(
            scanner,
            addr = %format_args!("0x{:012x}", selected.address),
            candidates = scan.report.candidates,
            sections = counts.sections,
            unique = counts.unique,
            stackable = counts.stackable,
            mods = counts.mods,
            "Account blob found"
        );
        blob_tx.send(selected.read).ok();
    }

    scan_report_result(&scan.report)
}

fn scan_report_result(report: &BlobScanReport) -> Result<(), DiagError> {
    if report.candidates > 0 {
        return Ok(());
    }
    if report.starts_found == 0 {
        return Err(DiagError::new(
            Source::Scanner,
            Kind::NotFound,
            "Account blob not found: no start marker in any readable memory region",
        )
        .with("regions_read", report.regions_read)
        .with("bytes_mb", report.bytes_read / 1_000_000));
    }

    let unresolved = report
        .starts_found
        .saturating_sub(report.too_large + report.rejected.len());
    let mut error = DiagError::new(
        Source::Scanner,
        Kind::Parse,
        "Account blob not found: no candidate could be read",
    )
    .with("candidates", report.starts_found)
    .with("too_large", report.too_large)
    .with("rejected", report.rejected.len())
    .with("no_end", unresolved);
    for (id, reason) in &report.rejected {
        error = error.caused_by_text(format!("candidate {id}: {reason}"));
    }
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::{scan_report_result, MAX_BLOB_BYTES};
    use hexdesk_blob::{scan_regions, BlobScanReport, RecordedRegions};

    fn account_blob(extra: &str, suits: &str) -> String {
        let padding = "x".repeat(60_000);
        format!(
            r#"{{"SubscribedToEmails":0,"RegularCredits":5,"PlayerLevel":3,"XPInfo":[],
"Suits":[{suits}],"MiscItems":[],"RawUpgrades":[],{extra}
"_pad":"{padding}","DeathSquadable":false}}"#
        )
    }

    const SUIT: &str = r#"{"ItemType":"/Lotus/Powersuits/Test/Test"}"#;

    fn walk(regions: Vec<(usize, Vec<u8>)>) -> BlobScanReport {
        let mut source = RecordedRegions::new(regions);
        scan_regions(&mut source, MAX_BLOB_BYTES).report
    }

    #[test]
    fn missing_start_marker_maps_to_not_found() {
        let report = walk(vec![
            (0x1000, vec![b'x'; 100_000]),
            (0x30000, vec![b'y'; 100_000]),
        ]);
        let error = scan_report_result(&report).unwrap_err();
        assert_eq!(error.code(), "scanner.not_found");
        assert_eq!(
            error.message(),
            "Account blob not found: no start marker in any readable memory region"
        );
        assert!(error
            .fields()
            .iter()
            .any(|(key, value)| key == "regions_read" && value == "2"));
    }

    #[test]
    fn rejected_candidates_keep_their_reason() {
        let broken = account_blob(r#""Broken":[1,,2],"#, SUIT);
        let report = walk(vec![(0x1000, broken.into_bytes())]);
        let error = scan_report_result(&report).unwrap_err();
        assert_eq!(error.code(), "scanner.parse");
        assert_eq!(
            error.message(),
            "Account blob not found: no candidate could be read"
        );
        assert_eq!(error.causes().len(), 1);
        assert!(error.causes()[0].starts_with("candidate 0: JSON could not be read:"));
    }

    #[test]
    fn readable_candidate_maps_to_success() {
        let report = walk(vec![(0x1000, account_blob("", SUIT).into_bytes())]);
        assert_eq!(report.candidates, 1);
        assert!(scan_report_result(&report).is_ok());
    }
}

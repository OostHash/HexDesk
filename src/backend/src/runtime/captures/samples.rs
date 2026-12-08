//! Samples saved for screen-reading tests: the reads of each visit and the
//! overlay windows, kept per flow until the test report is exported.

use std::path::PathBuf;

use hexdesk_overlays::feedback::RunId;
use hexdesk_overlays::{Flow, Overlay, SampleStore, VisitId};

fn samples() -> hexdesk_capture::TestSamples {
    hexdesk_capture::TestSamples::new(crate::app::paths::state_dir().join("testing"))
}

/// The start of the file names of samples `overlay` saved.
fn label(overlay: Overlay) -> &'static str {
    match overlay {
        Overlay::RelicPick => "pick",
        Overlay::RelicReward => "reward",
        Overlay::Riven => "riven",
    }
}

/// Whether screen reads of `visit` are saved.
pub(crate) fn capturing(visit: VisitId) -> bool {
    samples().capturing(visit)
}

/// Saves pixels and their structured OCR result for `visit`.
pub(crate) fn save_read(
    visit: VisitId,
    overlay: Overlay,
    bmp: &[u8],
    read: &hexdesk_capture::TextRead,
) {
    samples().save_read(visit, label(overlay), bmp, read);
}

/// Saves pixels and a caller-provided JSON OCR result for `visit`.
pub(crate) fn save_json(visit: VisitId, overlay: Overlay, bmp: &[u8], json: &[u8]) {
    samples().save_json(visit, label(overlay), bmp, json);
}

/// Saves the overlay window separately from the game capture.
pub(crate) fn save_overlay_window(visit: VisitId, overlay: Overlay, bmp: &[u8]) {
    samples().save_overlay_window(visit, label(overlay), bmp);
}

/// Stops every save and removes all test data. Used directly when the
/// overlay runtime is not running.
pub(crate) fn remove_all_files() -> Result<(), String> {
    samples().remove_all()
}

/// The [`SampleStore`] of the overlay runtime.
pub(crate) struct FsStore {
    samples: hexdesk_capture::TestSamples,
}

impl FsStore {
    /// Pending means unanswered, so a restart counts as ignoring it.
    /// Reported flows stay until they are exported or discarded.
    pub(crate) fn new() -> FsStore {
        let samples = samples();
        samples.start_session();
        FsStore { samples }
    }
}

impl SampleStore for FsStore {
    fn begin(&mut self, visit: VisitId) {
        self.samples.begin(visit);
    }

    fn stop(&mut self, flow: &Flow) {
        self.samples.stop(&flow.visits);
    }

    fn has_samples(&self, flow: &Flow) -> bool {
        self.samples.has_samples(&flow.visits)
    }

    fn discard(&mut self, flow: &Flow) {
        self.samples.discard(&flow.visits);
    }

    fn keep(&mut self, run: RunId, flow: &Flow) -> Result<(), String> {
        self.samples
            .keep(run, flow.id, flow.kind.name(), &flow.visits)
    }

    fn kept(&self) -> usize {
        self.samples.kept()
    }

    fn export(&mut self) -> Result<PathBuf, String> {
        let report = self.samples.take_report()?;
        let output_dir = dirs::download_dir().unwrap_or_else(|| self.samples.reports_dir());
        std::fs::create_dir_all(&output_dir).map_err(|error| error.to_string())?;
        let output = output_dir.join(format!(
            "hexdesk-test-report-{}.zip",
            jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S")
        ));
        let mut bundle = hexdesk_diag::Bundle::new();
        bundle.add_text("README.txt", hexdesk_capture::TestReport::README);
        let flows = serde_json::to_vec_pretty(&report.flows).map_err(|error| error.to_string())?;
        bundle.add_bytes("flows.json", flows);
        for (name, bytes) in report.files {
            bundle.add_bytes(&name, bytes);
        }
        bundle
            .write_to(&output)
            .map_err(|error| error.to_string())?;
        self.samples.discard_reports()?;
        Ok(output)
    }

    fn discard_reports(&mut self) -> Result<(), String> {
        self.samples.discard_reports()
    }

    fn remove_all(&mut self) -> Result<(), String> {
        self.samples.remove_all()
    }
}

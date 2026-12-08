//! Screen captures: what the activity console keeps so a user can see what
//! OCR was given (only the newest few), the samples saved for screen-reading
//! tests in `samples`, and capturing an overlay window in `window`.

pub(crate) mod samples;
pub(crate) mod window;

use std::sync::atomic::{AtomicBool, Ordering};

use hexdesk_diag::{DiagError, Kind, Source};

/// How many captures are kept; older ones are removed when a new one is saved.
/// A visit to a relic list saves two or three, so this keeps about twenty.
const KEEP: usize = 60;

/// Whether screen reads save what OCR was given (activity console setting).
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Whether the overlay window is saved each time it is drawn (activity
/// console setting).
static SCREENSHOTS: AtomicBool = AtomicBool::new(false);

/// Whether each screen read also saves the game frame with the areas it
/// reads outlined (activity console setting).
static AREAS: AtomicBool = AtomicBool::new(false);

/// The same areas are saved at most this often: a read retries several
/// times a second, and its areas do not move.
const AREAS_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// Whether screen reads save their read areas.
pub(crate) fn areas() -> bool {
    AREAS.load(Ordering::SeqCst)
}

/// Turns saving the read areas on or off.
pub(crate) fn set_areas(enabled: bool) {
    AREAS.store(enabled, Ordering::SeqCst);
}

/// Saves the game frame with `areas` outlined as `areas-<name>-<time>.bmp`,
/// when that option is on and these areas were not saved in the last
/// [`AREAS_EVERY`]. Logs the file name under the overlay key's source.
pub(crate) fn save_areas(
    name: &str,
    frame: &hexdesk_capture::Frame,
    areas: &[hexdesk_capture::Rect],
) {
    static LAST: std::sync::Mutex<Vec<(String, std::time::Instant)>> =
        std::sync::Mutex::new(Vec::new());
    if !AREAS.load(Ordering::SeqCst) {
        return;
    }
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last
            .iter()
            .any(|(n, at)| n == name && at.elapsed() < AREAS_EVERY)
        {
            return;
        }
        last.retain(|(n, _)| n != name);
        last.push((name.to_string(), std::time::Instant::now()));
    }
    let mut marked = frame.clone();
    let thickness = (frame.width / 640).max(2);
    for area in areas {
        marked.outline(*area, thickness);
    }
    if let Some(file) = save(&format!("areas-{name}"), &marked.to_bmp()) {
        hexdesk_diag::info!(overlay, capture = %file, "Read areas saved: {name}");
    }
}

/// Whether overlays save a screenshot once drawn.
pub(crate) fn screenshots() -> bool {
    SCREENSHOTS.load(Ordering::SeqCst)
}

/// Turns saving a screenshot each time an overlay is drawn on or off.
pub(crate) fn set_screenshots(enabled: bool) {
    SCREENSHOTS.store(enabled, Ordering::SeqCst);
}

/// Whether screen reads save their captures.
pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

/// Turns saving captures on or off.
pub(crate) fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
}

fn store() -> hexdesk_capture::CaptureStore {
    hexdesk_capture::CaptureStore::new(crate::app::paths::state_dir().join("captures"), KEEP)
}

/// Removes every OCR capture and its saved read. The folder is recreated by
/// the next capture that is enabled.
pub(crate) fn remove_all() -> Result<(), String> {
    store().clear().map_err(|error| error.to_string())
}

/// Saves a .bmp capture as `<prefix>-<time>.bmp` and returns the file name,
/// or None when it could not be written (logged).
pub(crate) fn save(prefix: &str, bmp: &[u8]) -> Option<String> {
    save_files(prefix, bmp, None)
}

/// Saves a capture with what OCR read in it: `<prefix>-<time>.bmp` and, next
/// to it, `<prefix>-<time>.json`. A recorded pair is a test fixture for the
/// readers. Returns the .bmp file name, or None when it could not be written
/// (logged).
pub(crate) fn save_read(
    prefix: &str,
    bmp: &[u8],
    read: &hexdesk_capture::TextRead,
) -> Option<String> {
    save_files(prefix, bmp, Some(read))
}

fn save_files(
    prefix: &str,
    bmp: &[u8],
    read: Option<&hexdesk_capture::TextRead>,
) -> Option<String> {
    let timestamp = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d-%H%M%S-%3f")
        .to_string();
    match store().save(prefix, &timestamp, bmp, read) {
        Ok(name) => Some(name),
        Err(error) => {
            let name = format!("{prefix}-{timestamp}.bmp");
            let _ = DiagError::new(
                Source::Overlay,
                Kind::Io,
                "Screen capture could not be saved",
            )
            .with("file", &name)
            .caused_by(&error)
            .log();
            None
        }
    }
}

/// Reads one saved capture for the activity console.
pub(crate) fn read(name: &str) -> std::io::Result<Vec<u8>> {
    store().read(name)
}

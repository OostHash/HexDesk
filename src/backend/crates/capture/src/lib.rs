//! HexDesk capture: pictures of the game window and the text OCR reads in
//! them.
//!
//! - [`capture_game`] captures the game window as a [`Frame`];
//!   [`capture_window`] captures one window's client area.
//! - [`recognize`] reads the text in a frame as a [`TextRead`]: lines of
//!   words, each with its place in the picture. A read can be saved as json
//!   with its picture, so readers can be tested on recorded screens.
//!
//! Windows has both. Other platforms get the same interface: OCR through
//! ocrs, and an error for capture until it is written for them.

mod engine;
mod read;
mod screen;
mod store;
mod test_samples;
mod thumbnail;

pub use engine::{
    languages, model_status, ocrs_fallback_ready, prepare_models, prepare_provider, provider_ready,
    recognize_bmp, recognize_bmp_with, redownload_models, remove_models, set_model_dir,
    set_ocrs_fallback_allowed, DownloadProgress, ModelState, ModelStatus, Provider,
};
pub use hexdesk_model::{bgra_to_bmp, Frame, Line, Rect, TextRead, Word};
pub use read::*;
pub use screen::{capture_game, capture_window, Capture, Method};
pub use store::{valid_capture_name, CaptureStore};
pub use test_samples::{TestReport, TestSamples};

/// Reads the text in a frame.
pub fn recognize(frame: &Frame) -> Result<TextRead, String> {
    recognize_bmp(&frame.to_bmp(), frame.width, frame.height)
}

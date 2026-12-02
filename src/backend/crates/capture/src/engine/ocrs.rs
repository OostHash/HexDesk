//! ocrs, a pure-Rust OCR engine (<https://github.com/robertknight/ocrs>).
//! It runs where Windows OCR is not available: no English language pack,
//! some LTSC and managed Windows images, other platforms. Its two model
//! files (about 12 MB) are downloaded to the model folder on first use.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten::Model;
use sha2::{Digest, Sha256};

use super::EngineError;
use hexdesk_model::{Line, TextRead, Word};

/// Hears the bytes of a download received so far, and how many there are.
pub type DownloadProgress = Arc<dyn Fn(u64, u64) + Send + Sync>;

/// What is known of one model.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ModelStatus {
    pub name: &'static str,
    /// The size of the pinned model.
    pub bytes: usize,
    pub state: ModelState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelState {
    /// No file.
    Missing,
    /// A file that does not match the pinned size and SHA-256.
    Invalid,
    /// The pinned model.
    Verified,
    /// A local file used instead; development builds only.
    Candidate,
}

struct ModelFile {
    name: &'static str,
    url: &'static str,
    bytes: usize,
    sha256: &'static str,
}

/// The pinned models: text detection, then text recognition.
const MODELS: [ModelFile; 2] = [
    ModelFile {
        name: "text-detection.onnx",
        url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx",
        bytes: 2_499_479,
        sha256: "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe",
    },
    ModelFile {
        name: "text-recognition.onnx",
        url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx",
        bytes: 9_713_177,
        sha256: "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5",
    },
];

static MODEL_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The engine once its models loaded. A failure is not kept, so the next
/// read tries again.
static ENGINE: Mutex<Option<OcrEngine>> = Mutex::new(None);

/// Sets the folder the models are kept in. Called once at startup.
pub(crate) fn set_model_dir(dir: PathBuf) {
    let _ = MODEL_DIR.set(dir);
}

fn valid_model(bytes: &[u8], model: &ModelFile) -> bool {
    bytes.len() == model.bytes && sha256_hex(bytes) == model.sha256
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The models are several megabytes, so a slow connection gets far longer
/// than the client's default timeout.
const MODEL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// The host the models come from, and the most one may send: the larger
/// model is about 10 MB.
fn source_policy() -> hexdesk_net::SourcePolicy {
    hexdesk_net::SourcePolicy::new(
        "OCR models",
        "ocrs-models.s3-accelerate.amazonaws.com",
        None,
        32 * hexdesk_net::MIB,
    )
}

/// The client for the model downloads. They share no host or rate limit with
/// the app's other requests, so this crate keeps its own, allowed only the
/// model host.
fn client() -> &'static hexdesk_net::Client {
    static CLIENT: OnceLock<hexdesk_net::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let client = hexdesk_net::Client::new(hexdesk_net::Config::default());
        client.allow(source_policy());
        client
    })
}

/// Writes `body` as `model` in `dir`, when it is that model. It is written to
/// a `.tmp` file and renamed when complete, so a cut-off write is never taken
/// for a model.
fn accept(dir: &Path, model: &ModelFile, body: &[u8]) -> Result<(), String> {
    if !valid_model(body, model) {
        tracing::warn!(
            model = model.name,
            bytes = body.len(),
            sha256 = %sha256_hex(body),
            "OCR model rejected"
        );
        return Err(format!(
            "{} did not match the expected size and SHA-256 checksum",
            model.name
        ));
    }
    let dest = dir.join(model.name);
    let tmp = dest.with_extension("tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &dest).map_err(|e| format!("rename to {}: {e}", dest.display()))?;
    tracing::info!(
        model = model.name,
        bytes = body.len(),
        sha256 = model.sha256,
        "OCR model downloaded and verified"
    );
    Ok(())
}

fn download(model: &ModelFile, progress: hexdesk_net::Progress) -> Result<Vec<u8>, String> {
    tracing::info!(
        url = model.url,
        model = model.name,
        "OCR model download started"
    );
    let options = hexdesk_net::Options {
        timeout: Some(MODEL_TIMEOUT),
        progress: Some(progress),
        ..hexdesk_net::Options::default()
    };
    let response = client()
        .send_with(&hexdesk_net::Request::get(model.url), &options)
        .map_err(|e| format!("download {e}"))?;
    if !response.is_success() {
        return Err(format!("download {}: HTTP {}", model.url, response.status));
    }
    Ok(response.body)
}

/// Puts every model that is not the pinned one in `dir`, from `fetch`.
fn ensure(
    dir: &Path,
    models: &[ModelFile],
    fetch: &dyn Fn(&ModelFile) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    for model in models {
        if state_in(dir, model) != ModelState::Verified {
            let _ = std::fs::remove_file(dir.join(model.name));
            accept(dir, model, &fetch(model)?)?;
        }
    }
    Ok(())
}

/// Deletes the models in `dir`, with what a cut-off write left.
fn remove_files(dir: &Path, models: &[ModelFile]) -> Result<(), String> {
    for model in models {
        let path = dir.join(model.name);
        for path in [path.with_extension("tmp"), path] {
            match std::fs::remove_file(&path) {
                Ok(()) => tracing::info!(file = %path.display(), "OCR model file removed"),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("remove {}: {e}", path.display())),
            }
        }
    }
    Ok(())
}

fn state_in(dir: &Path, model: &ModelFile) -> ModelState {
    match std::fs::read(dir.join(model.name)) {
        Ok(bytes) if valid_model(&bytes, model) => ModelState::Verified,
        Ok(_) => ModelState::Invalid,
        Err(_) => ModelState::Missing,
    }
}

/// Whether every model is in `dir` at its expected size.
fn all_present(dir: &Path, models: &[ModelFile]) -> bool {
    models.iter().all(|model| {
        std::fs::metadata(dir.join(model.name)).is_ok_and(|meta| meta.len() == model.bytes as u64)
    })
}

/// The local file used instead of `model`: a file of the model's name in the
/// folder `HEXDESK_OCR_CANDIDATE_DIR` names.
#[cfg(debug_assertions)]
fn candidate(model: &ModelFile) -> Option<PathBuf> {
    let dir = std::env::var_os("HEXDESK_OCR_CANDIDATE_DIR")?;
    let path = Path::new(&dir).join(model.name);
    path.is_file().then_some(path)
}

/// Release builds use the pinned models only.
#[cfg(not(debug_assertions))]
fn candidate(_model: &ModelFile) -> Option<PathBuf> {
    None
}

fn model_dir() -> Result<&'static PathBuf, String> {
    MODEL_DIR.get().ok_or_else(|| "model folder not set".into())
}

/// The model to load from `path`. A pinned model that does not load is
/// removed, so the next read downloads it again; a candidate is kept.
fn load_model(path: &Path, pinned: bool) -> Result<Model, String> {
    Model::load_file(path).map_err(|e| {
        if pinned {
            let _ = std::fs::remove_file(path);
        }
        format!("load {}: {e}", path.display())
    })
}

/// Puts the models in place and loads them. `progress` hears the downloads
/// that were needed as one.
fn load_engine(progress: &DownloadProgress) -> Result<OcrEngine, String> {
    let dir = model_dir()?;
    let candidates = MODELS.each_ref().map(candidate);
    let total: usize = MODELS
        .iter()
        .zip(&candidates)
        .filter(|(model, candidate)| {
            candidate.is_none() && state_in(dir, model) != ModelState::Verified
        })
        .map(|(model, _)| model.bytes)
        .sum();
    let mut received = 0;
    let mut loaded = Vec::with_capacity(MODELS.len());
    for (model, candidate) in MODELS.iter().zip(&candidates) {
        let path = match candidate {
            Some(path) => {
                let bytes =
                    std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
                tracing::info!(
                    model = model.name,
                    file = %path.display(),
                    bytes = bytes.len(),
                    sha256 = %sha256_hex(&bytes),
                    "OCR candidate model used"
                );
                path.clone()
            }
            None => {
                let missing = state_in(dir, model) != ModelState::Verified;
                let fetch = |model: &ModelFile| {
                    let report = Arc::clone(progress);
                    let before = received as u64;
                    let progress = hexdesk_net::Progress::new(move |bytes| {
                        report(before + bytes, total as u64);
                    });
                    download(model, progress)
                };
                ensure(dir, std::slice::from_ref(model), &fetch)?;
                if missing {
                    received += model.bytes;
                }
                tracing::info!(
                    model = model.name,
                    bytes = model.bytes,
                    sha256 = model.sha256,
                    "OCR model verified"
                );
                dir.join(model.name)
            }
        };
        loaded.push(load_model(&path, candidate.is_none())?);
    }
    let recognition_model = loaded.pop();
    let detection_model = loaded.pop();
    OcrEngine::new(OcrEngineParams {
        detection_model,
        recognition_model,
        ..Default::default()
    })
    .map_err(|e| format!("engine set-up: {e}"))
}

/// A listener that ignores the progress.
fn unheard() -> DownloadProgress {
    Arc::new(|_, _| {})
}

/// Whether a read can start without a download: the models are loaded, or
/// on disk at their expected size.
pub(crate) fn ready() -> bool {
    if ENGINE.try_lock().is_ok_and(|engine| engine.is_some()) {
        return true;
    }
    let Some(dir) = MODEL_DIR.get() else {
        return false;
    };
    MODELS
        .iter()
        .all(|model| candidate(model).is_some() || all_present(dir, std::slice::from_ref(model)))
}

/// Each model with whether it is present and verified.
pub(crate) fn status() -> Vec<ModelStatus> {
    MODELS
        .iter()
        .map(|model| ModelStatus {
            name: model.name,
            bytes: model.bytes,
            state: match (candidate(model), MODEL_DIR.get()) {
                (Some(_), _) => ModelState::Candidate,
                (None, Some(dir)) => state_in(dir, model),
                (None, None) => ModelState::Missing,
            },
        })
        .collect()
}

/// The engine, for the one that holds the lock. A read in progress holds it
/// too, so the models never change under a read.
fn engine() -> std::sync::MutexGuard<'static, Option<OcrEngine>> {
    ENGINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Downloads, validates and loads the models without performing a screen read.
pub(crate) fn prepare(progress: &DownloadProgress) -> Result<(), String> {
    let mut guard = engine();
    if guard.is_none() {
        *guard = Some(load_engine(progress)?);
    }
    Ok(())
}

/// Unloads the engine and deletes the models, after a read in progress.
pub(crate) fn remove() -> Result<(), String> {
    let mut guard = engine();
    *guard = None;
    remove_files(model_dir()?, &MODELS)
}

/// Removes the models, downloads the pinned ones again and loads them.
pub(crate) fn redownload(progress: &DownloadProgress) -> Result<(), String> {
    let mut guard = engine();
    *guard = None;
    remove_files(model_dir()?, &MODELS)?;
    *guard = Some(load_engine(progress)?);
    Ok(())
}

/// Reads the text in a .bmp file of `width` by `height` pixels.
pub(crate) fn recognize(bmp: &[u8], width: u32, height: u32) -> Result<TextRead, EngineError> {
    let mut guard = engine();
    if guard.is_none() {
        let loaded = load_engine(&unheard());
        *guard = Some(loaded.map_err(EngineError::Failed)?);
    }
    let Some(engine) = guard.as_ref() else {
        return Err(EngineError::NoEngine);
    };
    let failed =
        |step: &str, e: &dyn std::fmt::Display| EngineError::Failed(format!("[{step}] {e}"));
    let rgb = hexdesk_model::bmp_to_rgb(bmp, width, height);
    let source = ImageSource::from_bytes(&rgb, (width, height)).map_err(|e| failed("image", &e))?;
    let input = engine
        .prepare_input(source)
        .map_err(|e| failed("prepare", &e))?;
    let found = engine
        .detect_words(&input)
        .map_err(|e| failed("detect", &e))?;
    let groups = engine.find_text_lines(&input, &found);
    let recognized = engine
        .recognize_text(&input, &groups)
        .map_err(|e| failed("recognize", &e))?;

    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let lines = recognized
        .iter()
        .flatten()
        .map(|line| {
            let words: Vec<Word> = line
                .words()
                .map(|word| {
                    let r = word.bounding_rect();
                    Word {
                        text: word.to_string(),
                        left: r.left() as f32 / w,
                        top: r.top() as f32 / h,
                        width: r.width() as f32 / w,
                        height: r.height() as f32 / h,
                    }
                })
                .collect();
            Line {
                text: line.to_string(),
                words,
            }
        })
        .filter(|line| !line.text.trim().is_empty())
        .collect();
    Ok(TextRead {
        engine: "ocrs".into(),
        width,
        height,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_is_lower_case_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// The pinned model of the body `abc`.
    const ABC: ModelFile = ModelFile {
        name: "abc.onnx",
        url: "https://example/abc.onnx",
        bytes: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };

    /// An empty folder of its own for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hexdesk-ocr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn every_model_is_pinned() {
        for model in &MODELS {
            assert!(model.bytes > 0, "{}", model.name);
            assert_eq!(model.sha256.len(), 64, "{}", model.name);
            assert!(model.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(model.url.starts_with("https://"), "{}", model.url);
        }
    }

    #[test]
    fn a_model_of_the_wrong_size_or_hash_is_refused_and_leaves_no_file() {
        let dir = folder("refused");
        for body in [&b"ab"[..], b"abcd", b"abd", b""] {
            let fetch = |_: &ModelFile| Ok(body.to_vec());
            assert!(ensure(&dir, &[ABC], &fetch).is_err());
            assert_eq!(files(&dir), 0);
            assert_eq!(state_in(&dir, &ABC), ModelState::Missing);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_download_leaves_no_file() {
        let dir = folder("failed");
        let fetch = |_: &ModelFile| Err("timed out".to_string());
        assert_eq!(ensure(&dir, &[ABC], &fetch), Err("timed out".into()));
        assert_eq!(files(&dir), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_model_is_replaced_by_the_pinned_one() {
        let dir = folder("damaged");
        std::fs::write(dir.join(ABC.name), b"xyz").unwrap();
        assert_eq!(state_in(&dir, &ABC), ModelState::Invalid);
        ensure(&dir, &[ABC], &|_| Ok(b"abc".to_vec())).unwrap();
        assert_eq!(state_in(&dir, &ABC), ModelState::Verified);
        // A verified model is not downloaded again.
        ensure(&dir, &[ABC], &|_| panic!("no download expected")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn after_removal_no_model_file_is_left_and_the_models_are_not_ready() {
        let dir = folder("removed");
        ensure(&dir, &[ABC], &|_| Ok(b"abc".to_vec())).unwrap();
        std::fs::write(dir.join("abc.tmp"), b"a").unwrap();
        assert!(all_present(&dir, &[ABC]));
        remove_files(&dir, &[ABC]).unwrap();
        assert_eq!(files(&dir), 0);
        assert!(!all_present(&dir, &[ABC]));
        // Removing again is not an error.
        remove_files(&dir, &[ABC]).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_has_no_candidate_models() {
        let dir = folder("candidate");
        std::fs::write(dir.join(ABC.name), b"xyz").unwrap();
        std::env::set_var("HEXDESK_OCR_CANDIDATE_DIR", &dir);
        assert_eq!(candidate(&ABC), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_model_url_has_a_source_policy() {
        for model in &MODELS {
            assert!(source_policy().covers(model.url), "{}", model.url);
        }
    }
}

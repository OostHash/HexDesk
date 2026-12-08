//! Storage for diagnostic screen captures and their OCR reads.

use std::io;
use std::path::{Path, PathBuf};

use crate::TextRead;

/// A folder that keeps the newest diagnostic screen captures.
pub struct CaptureStore {
    dir: PathBuf,
    keep: usize,
}

impl CaptureStore {
    pub fn new(dir: PathBuf, keep: usize) -> Self {
        Self { dir, keep }
    }

    /// Removes every capture. The folder is recreated by the next save.
    pub fn clear(&self) -> io::Result<()> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        Ok(())
    }

    /// Saves a BMP and, when present, its OCR read under one timestamped stem.
    pub fn save(
        &self,
        prefix: &str,
        timestamp: &str,
        bmp: &[u8],
        read: Option<&TextRead>,
    ) -> io::Result<String> {
        let stem = format!("{prefix}-{timestamp}");
        let name = format!("{stem}.bmp");
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.dir.join(&name), bmp)?;
        if let Some(read) = read {
            std::fs::write(self.dir.join(format!("{stem}.json")), read.to_json())?;
        }
        prune(&self.dir, self.keep);
        Ok(name)
    }

    /// Reads one capture without allowing the name to escape the store.
    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        if !valid_capture_name(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a capture file name",
            ));
        }
        std::fs::read(self.dir.join(name))
    }
}

/// Whether `name` is a plain BMP capture name.
pub fn valid_capture_name(name: &str) -> bool {
    name.ends_with(".bmp")
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// The timestamp suffix of a capture file name, which orders all capture
/// kinds together by age.
fn time_of(name: &str) -> &str {
    let stem = name.strip_suffix(".bmp").unwrap_or(name);
    &stem[stem.len().saturating_sub(19)..]
}

fn prune(dir: &Path, keep: usize) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = read
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| valid_capture_name(name))
        .collect();
    names.sort_by(|a, b| time_of(a).cmp(time_of(b)));
    let excess = names.len().saturating_sub(keep);
    for name in names.into_iter().take(excess) {
        let _ = std::fs::remove_file(dir.join(&name));
        let _ = std::fs::remove_file(dir.join(name.replace(".bmp", ".json")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("hexdesk-captures-{name}-{}", std::process::id()))
    }

    #[test]
    fn only_plain_capture_names_are_valid() {
        assert!(valid_capture_name("overlay-key-20261119-214501-123.bmp"));
        assert!(!valid_capture_name("../logs/hexdesk.log"));
        assert!(!valid_capture_name("..\\secret.bmp"));
        assert!(!valid_capture_name("overlay-key.png"));
        assert!(!valid_capture_name(".bmp"));
    }

    #[test]
    fn pruning_keeps_the_newest() {
        let dir = test_dir("newest");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..5 {
            std::fs::write(dir.join(format!("k-2026111{i}.bmp")), b"x").unwrap();
        }
        prune(&dir, 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, vec!["k-20261113.bmp", "k-20261114.bmp"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pruning_orders_kinds_and_removes_the_matching_read() {
        let dir = test_dir("kinds");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "relic-pick-era-20261120-114814-617.bmp",
            "relic-pick-era-20261120-114814-617.json",
            "overlay-key-20261120-114832-739.bmp",
            "relic-list-20261120-114833-191.bmp",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        prune(&dir, 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec![
                "overlay-key-20261120-114832-739.bmp",
                "relic-list-20261120-114833-191.bmp"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_saves_reads_and_clears_captures() {
        let dir = test_dir("roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        let store = CaptureStore::new(dir.clone(), 2);

        let name = store
            .save("overlay-key", "20261120-114832-739", b"bmp", None)
            .unwrap();

        assert_eq!(name, "overlay-key-20261120-114832-739.bmp");
        assert_eq!(store.read(&name).unwrap(), b"bmp");
        assert_eq!(
            store.read("..\\secret.bmp").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        store.clear().unwrap();
        assert!(!dir.exists());
    }
}

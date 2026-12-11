//! The export index: one line per export file, `name!00_<hash>`.

use std::io::Cursor;

use crate::error::ExportError;
use crate::hash::ContentHash;

/// The image manifest's name in the index.
pub const MANIFEST: &str = "ExportManifest.json";

/// The most the unpacked index may hold. It names about twenty files in
/// under a kilobyte.
const MAX_UNPACKED: u64 = 64 * 1024;
/// The LZMA header: properties (1 byte), dictionary size (4) and unpacked
/// size (8, little-endian).
const HEADER: usize = 13;

/// An export file the index names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFile {
    /// The file name, such as `ExportManifest.json`.
    pub name: String,
    /// The MD5 of the file's contents.
    pub hash: ContentHash,
}

/// The files of the current export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    files: Vec<ExportFile>,
}

impl Index {
    /// The file called `name`.
    pub fn file(&self, name: &str) -> Option<&ExportFile> {
        self.files.iter().find(|file| file.name == name)
    }

    /// Every file, in index order.
    pub fn files(&self) -> &[ExportFile] {
        &self.files
    }
}

/// Reads the LZMA-packed index. It must name the image manifest; any line
/// that is not a plain JSON file name with a hash makes the whole index
/// invalid, since a changed format would make every name doubtful.
///
/// The index has a standard LZMA header but no end marker, so it is unpacked
/// to the size in its header. Python's and xz's strict readers refuse it for
/// that reason.
pub fn parse_index(packed: &[u8]) -> Result<Index, ExportError> {
    let text = unpack(packed)?;
    let mut files = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let invalid = || ExportError::Format {
            what: "export index",
            reason: format!("line {line:?} is not a file name with a hash"),
        };
        let (name, suffix) = line.split_once('!').ok_or_else(invalid)?;
        let hash = ContentHash::parse(suffix).ok_or_else(invalid)?;
        if !is_file_name(name) {
            return Err(invalid());
        }
        files.push(ExportFile {
            name: name.to_string(),
            hash,
        });
    }
    let index = Index { files };
    if index.file(MANIFEST).is_none() {
        return Err(ExportError::Format {
            what: "export index",
            reason: format!("it does not name {MANIFEST}"),
        });
    }
    Ok(index)
}

/// A plain JSON file name: letters, digits and `_`, then `.json`.
fn is_file_name(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|stem| {
        !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Unpacks the index to the size its header gives, refusing a header that
/// claims more than [`MAX_UNPACKED`] before anything is unpacked.
fn unpack(packed: &[u8]) -> Result<String, ExportError> {
    let size_bytes = packed
        .get(5..HEADER)
        .ok_or_else(|| ExportError::Unpack("shorter than an LZMA header".into()))?;
    let size = u64::from_le_bytes(size_bytes.try_into().expect("8 bytes"));
    if size > MAX_UNPACKED {
        return Err(ExportError::TooLarge {
            what: "export index",
            bytes: size,
        });
    }
    let options = lzma_rs::decompress::Options {
        unpacked_size: lzma_rs::decompress::UnpackedSize::ReadFromHeader,
        memlimit: Some(MAX_UNPACKED as usize),
        allow_incomplete: false,
    };
    let mut out = Vec::new();
    lzma_rs::lzma_decompress_with_options(&mut Cursor::new(packed), &mut out, &options)
        .map_err(|error| ExportError::Unpack(error.to_string()))?;
    String::from_utf8(out).map_err(|_| ExportError::Format {
        what: "export index",
        reason: "it is not UTF-8 text".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The English index as Digital Extremes served it on 2026-12-03.
    const INDEX: &[u8] = include_bytes!("../tests/data/index_en.txt.lzma");

    #[test]
    fn the_real_index_names_the_manifest() {
        let index = parse_index(INDEX).unwrap();
        let manifest = index.file(MANIFEST).unwrap();
        assert_eq!(manifest.hash.to_string(), "00_y10Y6QId+-io-dCB3GMEmg");
        assert_eq!(index.files().len(), 16);
        assert!(index.file("ExportWeapons_en.json").is_some());
        for table in crate::ItemTable::ALL {
            assert!(index.file(&table.file_name()).is_some(), "{table:?}");
        }
        assert!(index.file(&crate::ItemTable::Recipes.file_name()).is_some());
        assert!(index.file(crate::REGIONS).is_some());
    }

    #[test]
    fn a_header_that_claims_too_much_is_refused_before_unpacking() {
        let mut packed = INDEX.to_vec();
        packed[5..HEADER].copy_from_slice(&(10 * MAX_UNPACKED).to_le_bytes());
        assert!(matches!(
            parse_index(&packed),
            Err(ExportError::TooLarge { .. })
        ));
    }

    #[test]
    fn damaged_or_short_data_is_refused() {
        assert!(matches!(parse_index(b"short"), Err(ExportError::Unpack(_))));
        let truncated = &INDEX[..INDEX.len() / 2];
        assert!(matches!(
            parse_index(truncated),
            Err(ExportError::Unpack(_))
        ));
    }

    #[test]
    fn only_plain_json_names_are_file_names() {
        assert!(is_file_name("ExportManifest.json"));
        assert!(is_file_name("ExportWeapons_en.json"));
        for name in ["", ".json", "../x.json", "a/b.json", "x.txt", "x .json"] {
            assert!(!is_file_name(name), "{name:?}");
        }
    }
}

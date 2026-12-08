//! Why an export file was refused.

use std::fmt;

/// Why an export file cannot be used. The last valid copy stays in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// The index is not the LZMA data it should be.
    Unpack(String),
    /// The file is larger than the export ever needs.
    TooLarge { what: &'static str, bytes: u64 },
    /// The file's contents do not have the MD5 its parent names.
    HashMismatch { what: String },
    /// The file is not in the expected form.
    Format { what: &'static str, reason: String },
    /// The file is in the right form but holds far less than it should.
    Incomplete {
        what: &'static str,
        found: usize,
        min: usize,
    },
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Unpack(reason) => {
                write!(f, "export index could not be unpacked: {reason}")
            }
            ExportError::TooLarge { what, bytes } => {
                write!(
                    f,
                    "{what} is {bytes} bytes, more than the export ever needs"
                )
            }
            ExportError::HashMismatch { what } => {
                write!(f, "{what} does not match the hash the export index names")
            }
            ExportError::Format { what, reason } => write!(f, "{what} is not valid: {reason}"),
            ExportError::Incomplete { what, found, min } => {
                write!(f, "{what} holds {found} entries, fewer than {min}")
            }
        }
    }
}

impl std::error::Error for ExportError {}

//! Outcome of a conditional fetch, before the body is parsed.

/// A body from the source, or confirmation that the stored copy is current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched<T> {
    /// The source sent a new body, with the ETag it came with.
    New(T, Option<String>),
    /// The source confirmed the stored copy is current.
    NotModified,
}

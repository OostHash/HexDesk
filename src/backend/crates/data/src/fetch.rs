//! Outcome of a conditional fetch, before the body is parsed.

/// A body from the server, or confirmation that the stored copy is current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched<T> {
    /// The server sent a new body, with the ETag it came with.
    New(T, Option<String>),
    /// The server confirmed the stored copy is current.
    NotModified,
}

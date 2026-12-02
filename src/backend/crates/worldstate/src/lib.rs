//! HexDesk worldstate: what runs in the game now, without any I/O.
//!
//! The crate describes the requests and reads the answers; the app sends them
//! through `hexdesk-net`, stores the names and publishes the results.
//!
//! - [`api`]: the requests for the worldstate, its names and the news.
//! - [`Names`]: the English text of language paths and the solar nodes.
//! - [`parse`]: the worldstate in the shape the frontend reads.
//! - [`parse_news`]: the official announcements from Steam.
//! - [`is_news`]: whether an answer lists news.

pub mod api;
mod names;
mod news;
mod parse;

pub use names::{Names, Node};
pub use news::{is_news, parse_news};
pub use parse::{is_worldstate, parse};

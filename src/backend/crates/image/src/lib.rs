//! HexDesk images: which item image to download, from where, and the local
//! cache that the frontend reads.
//!
//! The [`schema`] lists where each item's icon may come from. This crate
//! checks that fetched bytes are a whole image of a sensible size and not
//! blank, stores it in one cache folder and serves those files to the
//! frontend over HTTP.

mod cache;
mod check;
mod glyph;
pub mod schema;
mod server;
mod source;

pub use cache::{download, ImageCache};
pub use check::{check, image_type, is_blank};
pub use glyph::{is_glyph, parse_ink, recolour};
pub use server::{serve, Icons};
pub use source::{is_plain_name, source_policy, url};

//! HexDesk images: which item image to download, from where, and the local
//! cache that the frontend reads.
//!
//! The catalogue names one image per item (`imageName`). This crate validates
//! that name, turns it into the CDN URL, checks that the fetched bytes are a
//! whole image of a sensible size, stores it in one cache folder and serves
//! those files to the frontend over HTTP.

mod cache;
mod check;
mod server;
mod source;

pub use cache::{prewarm, ImageCache};
pub use check::{check, image_type};
pub use server::serve;
pub use source::{is_plain_name, source_policy, url};

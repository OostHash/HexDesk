//! HexDesk market: warframe.market and the HexDeskPricing bulk prices,
//! without any I/O.
//!
//! The crate describes requests and reads answers; the app sends them through
//! `hexdesk-net` and keeps the session and the prices.
//!
//! - [`api`]: every warframe.market request and WebSocket message.
//! - [`parse`]: reading warframe.market answers.
//! - [`bulk`]: the HexDeskPricing bulk price files.
//! - [`MarketIndex`]: which market item a game item is, by game path.
//! - [`Session`]: the login state and the auth headers it gives.

pub mod api;
pub mod bulk;
mod identity;
pub mod parse;
mod session;
mod slug;
mod types;

pub use identity::{MarketIndex, MarketItem};
pub use session::{SavedTokens, Session};
pub use slug::{sanitize_display_name, to_wfm_slug};
pub use types::{RivenAttribute, WfmItem, WfmTopItem};

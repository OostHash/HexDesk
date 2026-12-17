//! HexDesk market: warframe.market and the HexDeskPricing bulk prices,
//! without any I/O.
//!
//! The crate describes requests and reads answers; the app sends them through
//! `hexdesk-net`, keeps the session and stores the prices.
//!
//! - [`api`]: every warframe.market request and WebSocket message.
//! - [`check_auction_prices`]: what a riven auction may be posted with.
//! - [`parse`]: reading warframe.market answers.
//! - [`book`]: an item's order book and price history, and what is accepted
//!   of them.
//! - [`bulk`]: the HexDeskPricing bulk price files.
//! - [`MarketIndex`]: which market item a game item is, by game path.
//! - [`MarketEntry`]: which market item a catalogue item is, and its set.
//! - [`PriceStore`]: every price by slug, with where it came from and when.
//! - [`Session`]: the login state and the auth headers it gives.
//! - [`orders`]: the player's own orders, and what is accepted of them.
//! - [`sale`]: what a finished sale does to the player's sell orders.
//! - [`presence`]: how HexDesk sets the player's status.
//! - [`socket`]: the messages of the WebSocket that stays open, and what is
//!   accepted from it.
//! - [`WhisperInbox`]: the trade whispers, which trade answers which and how
//!   long an answered one stays.

pub mod api;
mod auction;
pub mod book;
pub mod bulk;
mod catalogue;
mod identity;
mod inbox;
mod item;
pub mod orders;
pub mod parse;
pub mod presence;
mod prices;
pub mod sale;
mod session;
mod slug;
pub mod socket;
mod types;
pub mod whisper;

pub use auction::{check_auction_prices, AuctionPriceError};
pub use catalogue::{entries, entry_of, MarketEntry};
pub use identity::{ListError, MarketIndex, MarketItem};
pub use inbox::{TradeWhisper, WhisperInbox, ANSWERED_STAYS_MS, INBOX_SIZE};
pub use item::ItemOptions;
pub use prices::{Price, PriceStore, Provider};
pub use session::{SavedTokens, Session};
pub use slug::{sanitize_display_name, to_wfm_slug};
pub use types::{RivenAttribute, WfmItem, WfmTopItem};
pub use whisper::{whisper, Whisper};

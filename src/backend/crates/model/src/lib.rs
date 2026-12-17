//! HexDesk model: value types shared by the crates, without any I/O.
//!
//! - [`Frame`] and [`Rect`]: a picture of the game and a part of it.
//! - [`TextRead`], [`Line`] and [`Word`]: the text OCR read in a picture.
//! - [`Request`] and [`Response`]: an HTTP request a domain crate describes
//!   and the response it is handed. `hexdesk-net` sends them.
//! - [`RateLimit`]: a rate rule of a source, kept by `hexdesk-net`.
//! - [`Bounds`]: how many records a dataset may plausibly hold.
//! - [`Fetched`]: whether a conditional fetch sent a body or confirmed the
//!   stored copy.
//! - [`fissure_accepts`]: which relics open in a void fissure.
//! - [`ItemId`], [`MarketSlug`] and [`ItemIndex`]: item identities and the
//!   one place that resolves paths, aliases and display names to them.
//! - [`NightwaveChallenge`] and [`BountyChallenge`]: challenges by name, as the
//!   worldstate and the bounty cycle refer to them only by path.
//! - [`RivenStats`]: the stats each riven type can roll, as the game data gives
//!   them.
//! - [`Standing`]: the player's standing with the syndicates.
//! - [`CircuitRun`]: the player's progress in The Circuit.
//!
//! Domain crates depend on this crate instead of on the infrastructure crates
//! that produce or consume these values, so they stay free of I/O.

mod bounds;
mod challenge;
mod circuit;
mod fetch;
mod fissure;
mod frame;
mod http;
mod item;
mod riven;
mod standing;
mod text;

pub use bounds::{Bounds, Implausible};
pub use challenge::{BountyChallenge, NightwaveChallenge};
pub use circuit::{CircuitRun, CircuitRunTier};
pub use fetch::Fetched;
pub use fissure::{fissure_accepts, FISSURE_TIERS};
pub use frame::{bgra_to_bmp, bmp_to_rgb, Frame, Rect};
pub use http::{host_and_path, Method, RateLimit, Request, Response, SourcePolicy, MIB};
pub use item::{ItemId, ItemIndex, MarketSlug, NameMatch, PathMatch};
pub use riven::{RivenStat, RivenStats};
pub use standing::{Standing, SyndicateStanding};
pub use text::{Line, TextRead, Word};

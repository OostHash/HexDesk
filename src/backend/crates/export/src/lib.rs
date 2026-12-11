//! HexDesk Public Export: Digital Extremes' export of game data, without any
//! I/O.
//!
//! The export starts at an LZMA-packed index that names each export file
//! with the MD5 of its contents. The image manifest in it maps an item's
//! `uniqueName` to the path of its icon, again with the icon's MD5. The
//! crate describes the requests, reads the answers and checks every file
//! against the hash its parent names, so all trust rests on the index
//! fetched over HTTPS. The app fetches and stores the files.
//!
//! - [`api`]: the requests and the source policies.
//! - [`parse_index`]: the index and the files it names.
//! - [`parse_manifest`]: the image manifest, checked against the index.
//! - [`parse_item_names`] and [`parse_node_names`]: the English item and
//!   solar node names, checked against the index.
//! - [`ContentHash`]: the MD5 behind each file name.
//!
//! See <https://warframe.fandom.com/wiki/Public_Export>.

pub mod api;
mod error;
mod hash;
mod index;
mod manifest;
mod names;

pub use error::ExportError;
pub use hash::ContentHash;
pub use index::{parse_index, ExportFile, Index, MANIFEST};
pub use manifest::{parse_manifest, Manifest, Texture, MIN_TEXTURES};
pub use names::{
    parse_blueprint_results, parse_item_names, parse_node_names, BlueprintResults, ExportItem,
    ItemNames, ItemTable, NodeNames, MIN_NODES, REGIONS,
};

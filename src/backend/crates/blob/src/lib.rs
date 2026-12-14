//! HexDesk account blob: the inventory JSON the game keeps in memory.
//!
//! The crate has no I/O. The app supplies readable process-memory regions;
//! this crate stitches them, selects the best account blob and reads what the
//! player owns from it.
//!
//! - [`scan_regions`] stitches and selects blob candidates from a
//!   [`RegionSource`].
//! - [`find_blob_end`], [`blob_seed_offsets`] and [`extract_blob_json`]
//!   locate the blob in a stitched buffer.
//! - [`read_blob`] reads a blob section by section into a [`BlobRead`], which
//!   says per section whether it was read, missing or unreadable, or says why
//!   the buffer is not an account blob ([`BlobReject`]).
//!   [`BlobRead::to_inventory`] turns the sections into a [`BlobInventory`].
//! - [`SECTIONS`] lists the sections that are read and what each one holds.

mod bounds;
mod inventory;
mod parse;
mod read;
mod region_source;
mod riven;
mod scan;
mod section_read;
mod sections;

pub use bounds::{
    blob_seed_offsets, extract_blob_json, extract_blob_json_ref, find_blob_end, ALT_STARTS,
    END_MARKERS, END_MARKER_MAX_LEN, START_MARKER,
};
pub use inventory::{
    xp_to_rank, ArchonShard, BlobCircuitTier, BlobCircuitTrack, BlobInventory, BlobPendingRecipe,
    BlobRivenEntry, BlobRivenStat, BlobStackableEntry, BlobStanding, BlobUniqueEntry, LeftOutEntry,
    ModCount, RivenState,
};
pub use parse::{read_blob, BlobReject};
pub use region_source::{RecordedRegions, RegionSource};
pub use riven::compute_riven_mod_name;
pub use scan::{read_cached_blob, scan_regions, BlobScan, BlobScanReport, ScannedBlob};
pub use section_read::{BlobRead, ItemCounts, SectionContent, SectionRead, SectionState};
pub use sections::{Scalar, Section, SectionKind, SECTIONS};

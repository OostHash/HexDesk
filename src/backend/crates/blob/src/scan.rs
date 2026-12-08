use std::collections::VecDeque;

use crate::{
    blob_seed_offsets, find_blob_end, read_blob, BlobRead, BlobReject, RegionSource, ALT_STARTS,
    END_MARKERS, END_MARKER_MAX_LEN, START_MARKER,
};

const MISSION_DELTA: &[u8] = b"\"InventoryChanges\":";
const LOTUS_KEY: &[u8] = b"/Lotus/";
const ANCHORS: &[&[u8]] = &[
    b"\"SubscribedToEmails\"",
    b"\"MiscItems\":[",
    b"\"Suits\":[",
    b"\"LongGuns\":[",
    b"\"Melee\":[",
    b"\"Pistols\":[",
];
const MAX_CANDIDATE_SEEDS: usize = 6;
const EXTRA_SEED_BUDGET: u64 = 64 * 1024 * 1024;
const PREFIX_BYTES: usize = 8 * 1024 * 1024;
const REGION_GAP: usize = 4096;

/// The selected account blob and its process address.
pub struct ScannedBlob {
    pub address: usize,
    pub read: BlobRead,
}

/// What one complete region walk found.
#[derive(Debug, Default)]
pub struct BlobScanReport {
    pub regions_read: usize,
    pub starts_found: usize,
    pub candidates: usize,
    pub too_large: usize,
    pub rejected: Vec<(usize, BlobReject)>,
    pub bytes_read: u64,
    pub search_ms: u64,
}

/// Result of scanning every supplied memory region.
pub struct BlobScan {
    pub selected: Option<ScannedBlob>,
    pub report: BlobScanReport,
}

/// Reads and validates the blob at a previously selected process address.
pub fn read_cached_blob(
    source: &dyn RegionSource,
    cached_addr: usize,
    max_blob_bytes: usize,
) -> Option<BlobRead> {
    if !source.is_readable(cached_addr) {
        tracing::debug!(
            target: "hexdesk::scanner",
            addr = format_args!("0x{cached_addr:012x}"),
            "Cached blob address no longer mapped"
        );
        return None;
    }

    let (mut next_addr, first_bytes) = source.read_at(cached_addr, max_blob_bytes)?;
    if first_bytes.len() < 8 {
        tracing::debug!(
            target: "hexdesk::scanner",
            addr = format_args!("0x{cached_addr:012x}"),
            "Cached blob address returned fewer than 8 bytes"
        );
        return None;
    }

    let is_mission = memchr::memmem::find(&first_bytes, MISSION_DELTA).is_some();
    let has_anchor = ANCHORS
        .iter()
        .any(|anchor| memchr::memmem::find(&first_bytes, anchor).is_some());
    let has_lotus = memchr::memmem::find(&first_bytes, LOTUS_KEY).is_some();
    if is_mission || (!has_anchor && !has_lotus) || !first_bytes.starts_with(b"{\"") {
        tracing::debug!(
            target: "hexdesk::scanner",
            addr = format_args!("0x{cached_addr:012x}"),
            "No blob at the cached address"
        );
        return None;
    }

    let mut stitched = first_bytes;
    while stitched.len() < max_blob_bytes && find_blob_end(&stitched).is_none() {
        let remaining = max_blob_bytes - stitched.len();
        let Some((end, bytes)) = source.read_at(next_addr, remaining) else {
            break;
        };
        next_addr = end;
        if bytes.is_empty() {
            break;
        }
        stitched.extend_from_slice(&bytes);
    }

    memchr::memmem::find(&stitched, START_MARKER)
        .is_some()
        .then(|| read_blob(&stitched).ok())
        .flatten()
}

/// Stitches account-blob candidates and selects the most complete valid one.
pub fn scan_regions(source: &mut dyn RegionSource, max_blob_bytes: usize) -> BlobScan {
    struct ActiveScan {
        data: Vec<u8>,
        id: usize,
        seed_addr: usize,
        search_from: usize,
    }

    struct PrefixChunk {
        addr: usize,
        end_addr: usize,
        data: Vec<u8>,
    }

    let mut scans: Vec<ActiveScan> = Vec::new();
    let mut next_scan_id = 0usize;
    let mut prefix: VecDeque<PrefixChunk> = VecDeque::new();
    let mut regions_read = 0usize;
    let mut starts_found = 0usize;
    let mut search_time = std::time::Duration::ZERO;
    let mut bytes_read = 0u64;
    let mut candidate_at_bytes: Option<u64> = None;
    let mut completed: Vec<(usize, BlobRead)> = Vec::new();
    let mut too_large = 0usize;
    let mut rejected: Vec<(usize, BlobReject)> = Vec::new();

    loop {
        let seed_budget_exhausted =
            candidate_at_bytes.is_some_and(|at| bytes_read.saturating_sub(at) > EXTRA_SEED_BUDGET);
        let no_more_seeds = starts_found >= MAX_CANDIDATE_SEEDS || seed_budget_exhausted;
        if no_more_seeds && scans.is_empty() {
            break;
        }

        let Some((region_addr, chunk)) = source.next_region() else {
            break;
        };
        let chunk_len = chunk.len();
        bytes_read += chunk_len as u64;
        regions_read += 1;

        scans.retain_mut(|scan| {
            let search_from = scan.search_from;
            scan.search_from = scan.data.len().saturating_sub(END_MARKER_MAX_LEN - 1);
            scan.data.extend_from_slice(chunk);
            if scan.data.len() > max_blob_bytes {
                tracing::debug!(
                    target: "hexdesk::scanner",
                    candidate = scan.id,
                    max_mb = max_blob_bytes / 1024 / 1024,
                    "Candidate dropped: no end marker within the size limit"
                );
                too_large += 1;
                return false;
            }

            let window = &scan.data[search_from..];
            let has_end = END_MARKERS
                .iter()
                .any(|marker| memchr::memmem::find(window, marker).is_some());
            if !has_end || find_blob_end(&scan.data).is_none() {
                return true;
            }

            match read_blob(&scan.data) {
                Ok(read) => {
                    let counts = read.item_counts();
                    tracing::debug!(
                        target: "hexdesk::scanner",
                        candidate = scan.id,
                        addr = %format_args!("0x{:012x}", scan.seed_addr),
                        sections = counts.sections,
                        unique = counts.unique,
                        stackable = counts.stackable,
                        mods = counts.mods,
                        "Candidate read"
                    );
                    if candidate_at_bytes.is_none() {
                        candidate_at_bytes = Some(bytes_read);
                    }
                    completed.push((scan.seed_addr, read));
                }
                Err(reason) => {
                    tracing::debug!(
                        target: "hexdesk::scanner",
                        candidate = scan.id,
                        addr = %format_args!("0x{:012x}", scan.seed_addr),
                        reason = %reason,
                        "Candidate rejected"
                    );
                    rejected.push((scan.id, reason));
                }
            }
            false
        });

        if no_more_seeds {
            continue;
        }

        let search_started = std::time::Instant::now();
        let has_start = memchr::memmem::find(chunk, START_MARKER).is_some();
        let has_alt_start = ALT_STARTS
            .iter()
            .any(|marker| memchr::memmem::find(chunk, marker).is_some());
        let is_mission = memchr::memmem::find(chunk, MISSION_DELTA).is_some();
        let has_anchor = ANCHORS
            .iter()
            .any(|anchor| memchr::memmem::find(chunk, anchor).is_some());
        let has_lotus = memchr::memmem::find(chunk, LOTUS_KEY).is_some();
        let qualifies = (has_start || has_alt_start) && !is_mission && (has_anchor || has_lotus);
        search_time += search_started.elapsed();

        if !has_start && !is_mission && (has_anchor || has_lotus) {
            let chunk_data = if chunk_len > PREFIX_BYTES {
                chunk[chunk_len - PREFIX_BYTES..].to_vec()
            } else {
                while prefix.iter().map(|part| part.data.len()).sum::<usize>() + chunk_len
                    > PREFIX_BYTES
                    && !prefix.is_empty()
                {
                    prefix.pop_front();
                }
                chunk.to_vec()
            };
            let stored_len = chunk_data.len();
            prefix.push_back(PrefixChunk {
                addr: region_addr + (chunk_len - stored_len),
                end_addr: region_addr + chunk_len,
                data: chunk_data,
            });
        }

        if !qualifies {
            continue;
        }

        let mut combined = Vec::new();
        let mut blob_start_addr = region_addr;
        let mut expected_end = region_addr;
        let mut chain = Vec::new();
        for (index, part) in prefix.iter().enumerate().rev() {
            if part.end_addr <= expected_end && part.end_addr + REGION_GAP >= expected_end {
                chain.push(index);
                expected_end = part.addr;
            } else if part.end_addr < expected_end.saturating_sub(REGION_GAP) {
                break;
            }
        }
        chain.reverse();
        for index in chain {
            let part = &prefix[index];
            if combined.is_empty() {
                blob_start_addr = part.addr;
            }
            combined.extend_from_slice(&part.data);
        }
        combined.extend_from_slice(chunk);

        let (start_offset, json_open) = blob_seed_offsets(&combined);
        let seed_addr = blob_start_addr + json_open;
        let id = next_scan_id;
        next_scan_id += 1;
        starts_found += 1;
        tracing::debug!(
            target: "hexdesk::scanner",
            candidate = id,
            addr = %format_args!("0x{region_addr:012x}"),
            start_offset,
            json_open,
            seed = %format_args!("0x{seed_addr:012x}"),
            prefix_bytes = combined.len() - chunk_len,
            "Candidate found"
        );

        let seed = combined[json_open..].to_vec();
        if find_blob_end(&seed).is_none() {
            scans.push(ActiveScan {
                data: seed,
                id,
                seed_addr,
                search_from: 0,
            });
            continue;
        }

        match read_blob(&seed) {
            Ok(read) => {
                let counts = read.item_counts();
                tracing::debug!(
                    target: "hexdesk::scanner",
                    candidate = id,
                    addr = %format_args!("0x{seed_addr:012x}"),
                    sections = counts.sections,
                    unique = counts.unique,
                    stackable = counts.stackable,
                    mods = counts.mods,
                    "Candidate read"
                );
                if candidate_at_bytes.is_none() {
                    candidate_at_bytes = Some(bytes_read);
                }
                completed.push((seed_addr, read));
            }
            Err(reason) => {
                tracing::debug!(
                    target: "hexdesk::scanner",
                    candidate = id,
                    addr = %format_args!("0x{seed_addr:012x}"),
                    reason = %reason,
                    "Candidate rejected"
                );
                rejected.push((id, reason));
            }
        }
    }

    let candidates = completed.len();
    let selected = completed
        .into_iter()
        .max_by_key(|(_, read)| read.item_counts().total())
        .map(|(address, read)| ScannedBlob { address, read });

    BlobScan {
        selected,
        report: BlobScanReport {
            regions_read,
            starts_found,
            candidates,
            too_large,
            rejected,
            bytes_read,
            search_ms: search_time.as_millis() as u64,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{read_cached_blob, scan_regions};
    use crate::{BlobInventory, RecordedRegions};

    const MAX_BLOB_BYTES: usize = 20 * 1024 * 1024;

    fn make_blob(fields: &str) -> Vec<u8> {
        let padding = "x".repeat(60_000);
        format!(
            r#"{{"SubscribedToEmails":0,
"RegularCredits":0,"FusionPoints":0,"PremiumCredits":0,"PremiumCreditsFree":0,"PlayerLevel":0,
"FlavourItems":[],"InfestedFoundry":{{}},"PendingRecipes":[],"RawUpgrades":[],"Upgrades":[],"WeaponSkins":[],"XPInfo":[],
"Suits":[{{"ItemType":"/Lotus/Powersuits/Test/Test"}}],"LongGuns":[],"Pistols":[],"Melee":[],"SpaceSuits":[],"SpaceMelee":[],"SpaceGuns":[],"Sentinels":[],"SentinelWeapons":[],"KubrowPets":[],"OperatorAmps":[],"MechSuits":[],
"MiscItems":[],"Recipes":[],"FusionTreasures":[],"CrewShipRawSalvage":[],"ShipDecorations":[],
"_pad":"{padding}",
{fields},
"DeathSquadable":false}}"#
        )
        .into_bytes()
    }

    fn scan(regions: Vec<(usize, Vec<u8>)>) -> Option<BlobInventory> {
        let mut source = RecordedRegions::new(regions);
        scan_regions(&mut source, MAX_BLOB_BYTES)
            .selected
            .map(|selected| selected.read.to_inventory())
    }

    #[test]
    fn cached_blob_can_continue_in_the_next_region() {
        let blob = make_blob(r#""RegularCredits":321"#);
        let middle = blob.len() / 2;
        let source = RecordedRegions::new(vec![
            (0x1000, blob[..middle].to_vec()),
            (0x1000 + middle, blob[middle..].to_vec()),
        ]);
        let read = read_cached_blob(&source, 0x1000, MAX_BLOB_BYTES).expect("cached blob");
        assert_eq!(read.to_inventory().credits, 321);
    }

    #[test]
    fn single_region_blob_is_parsed() {
        let blob = make_blob(r#""RegularCredits":12345"#);
        let inventory = scan(vec![(0x1000, blob)]).expect("blob");
        assert_eq!(inventory.credits, 12345);
    }

    #[test]
    fn blob_spanning_two_regions_is_stitched() {
        let blob = make_blob(r#""RegularCredits":999"#);
        let middle = blob.len() / 2;
        let inventory = scan(vec![
            (0x1000, blob[..middle].to_vec()),
            (0x1000 + middle, blob[middle..].to_vec()),
        ])
        .expect("blob");
        assert_eq!(inventory.credits, 999);
    }

    #[test]
    fn mission_delta_region_is_skipped() {
        let delta = b"\"InventoryChanges\":[{\"Credits\":1}]".to_vec();
        let blob = make_blob(r#""RegularCredits":77"#);
        let inventory = scan(vec![(0x1000, delta), (0x2000, blob)]).expect("blob");
        assert_eq!(inventory.credits, 77);
    }

    #[test]
    fn oversized_candidate_does_not_hide_a_valid_blob() {
        let mut open = make_blob(r#""RegularCredits":1"#);
        open.pop();
        open.extend(vec![b' '; MAX_BLOB_BYTES + 1]);

        let valid = make_blob(r#""RegularCredits":42"#);
        let inventory = scan(vec![(0x1000, open), (0x9000_0000, valid)]).expect("blob");
        assert_eq!(inventory.credits, 42);
    }

    #[test]
    fn the_most_complete_candidate_wins_at_either_address() {
        let stale = make_blob(r#""RegularCredits":1"#);
        let current = make_blob(
            r#""RegularCredits":2,"Suits":[{"ItemType":"/Lotus/Powersuits/A/A"},{"ItemType":"/Lotus/Powersuits/B/B"},{"ItemType":"/Lotus/Powersuits/C/C"}]"#,
        );

        for regions in [
            vec![(0x1000, stale.clone()), (0x9000, current.clone())],
            vec![(0x1000, current.clone()), (0x9000, stale.clone())],
        ] {
            let inventory = scan(regions).expect("blob");
            assert_eq!(inventory.credits, 2);
            assert_eq!(inventory.unique_items.len(), 3);
        }
    }
}

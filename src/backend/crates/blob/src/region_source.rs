/// Streams readable memory chunks for the blob stitcher.
///
/// Each chunk's address must match its bytes. An unreadable gap ends a
/// contiguous read instead of being hidden by advancing to another mapping.
pub trait RegionSource {
    /// Yields the next readable chunk in ascending address order.
    ///
    /// The returned bytes remain valid until the next call.
    fn next_region(&mut self) -> Option<(usize, &[u8])>;

    /// Reports whether `addr` can still be read from its current mapping.
    fn is_readable(&self, addr: usize) -> bool;

    /// Reads at most `max_len` bytes starting at `addr`.
    ///
    /// The returned address is immediately after the returned bytes. A short
    /// read means the following address is not part of the same readable span.
    fn read_at(&self, addr: usize, max_len: usize) -> Option<(usize, Vec<u8>)>;
}

/// In-memory region source for deterministic scans and recorded captures.
pub struct RecordedRegions {
    regions: Vec<(usize, Vec<u8>)>,
    pos: usize,
    buf: Vec<u8>,
}

impl RecordedRegions {
    pub fn new(regions: Vec<(usize, Vec<u8>)>) -> Self {
        Self {
            regions,
            pos: 0,
            buf: Vec::new(),
        }
    }
}

impl RegionSource for RecordedRegions {
    fn next_region(&mut self) -> Option<(usize, &[u8])> {
        let (base, bytes) = self.regions.get(self.pos)?;
        self.buf.clear();
        self.buf.extend_from_slice(bytes);
        self.pos += 1;
        Some((*base, &self.buf))
    }

    fn is_readable(&self, addr: usize) -> bool {
        self.regions
            .iter()
            .any(|(base, bytes)| (*base..*base + bytes.len()).contains(&addr))
    }

    fn read_at(&self, addr: usize, max_len: usize) -> Option<(usize, Vec<u8>)> {
        for (base, bytes) in &self.regions {
            let end = base + bytes.len();
            if (*base..end).contains(&addr) {
                let avail = (end - addr).min(max_len);
                return Some((addr + avail, bytes[addr - base..][..avail].to_vec()));
            }
        }
        None
    }
}

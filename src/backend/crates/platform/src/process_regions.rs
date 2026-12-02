use crate::{MemoryRegionInfo, ProcessHandle};
use std::cell::Cell;

/// Statistics collected while walking a process's readable memory regions.
#[derive(Debug, Default, Clone)]
pub struct RegionStats {
    pub regions_skipped: usize,
    pub enumerate_ms: f64,
    pub read_ms: f64,
}

#[derive(Debug, Default)]
struct Stats {
    regions_skipped: Cell<usize>,
    enumerate_ms: Cell<f64>,
    read_ms: Cell<f64>,
}

impl Stats {
    fn snapshot(&self) -> RegionStats {
        RegionStats {
            regions_skipped: self.regions_skipped.get(),
            enumerate_ms: self.enumerate_ms.get(),
            read_ms: self.read_ms.get(),
        }
    }
}

/// Caller-supplied predicate for skipping uninteresting memory regions.
pub type RegionFilter = Box<dyn Fn(&MemoryRegionInfo) -> bool + Send>;

/// Walks readable process memory in bounded chunks.
pub struct ProcessRegions {
    handle: Box<dyn ProcessHandle>,
    addr: usize,
    min_region: usize,
    read_cap: usize,
    chunk: usize,
    deadline: Option<std::time::Instant>,
    filter: Option<RegionFilter>,
    current: Option<MemoryRegionInfo>,
    offset: usize,
    buf: Vec<u8>,
    stats: Stats,
}

impl ProcessRegions {
    pub fn new(
        handle: Box<dyn ProcessHandle>,
        min_region: usize,
        read_cap: usize,
        chunk: usize,
        deadline: Option<std::time::Instant>,
        filter: Option<RegionFilter>,
    ) -> Self {
        Self {
            handle,
            addr: 0,
            min_region,
            read_cap,
            chunk,
            deadline,
            filter,
            current: None,
            offset: 0,
            buf: Vec::new(),
            stats: Stats::default(),
        }
    }

    fn expired(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
    }

    fn next_passing_region(&mut self) -> Option<MemoryRegionInfo> {
        let started = std::time::Instant::now();
        loop {
            if self.expired() {
                return None;
            }
            let region = self.handle.regions_from(self.addr).next()?;
            self.addr = region.base_address + region.region_size;
            self.stats
                .enumerate_ms
                .set(self.stats.enumerate_ms.get() + started.elapsed().as_secs_f64() * 1000.0);

            if !region.is_committed || !region.is_readable {
                self.stats
                    .regions_skipped
                    .set(self.stats.regions_skipped.get() + 1);
                continue;
            }
            if self.filter.as_ref().is_some_and(|filter| !filter(&region)) {
                self.stats
                    .regions_skipped
                    .set(self.stats.regions_skipped.get() + 1);
                continue;
            }
            if region.region_size < self.min_region {
                self.stats
                    .regions_skipped
                    .set(self.stats.regions_skipped.get() + 1);
                continue;
            }
            return Some(region);
        }
    }

    /// Yields the next readable chunk in ascending address order.
    pub fn next_region(&mut self) -> Option<(usize, &[u8])> {
        loop {
            if self.expired() {
                return None;
            }

            if let Some(ref region) = self.current {
                if self.offset < region.region_size {
                    let base = region.base_address + self.offset;
                    let remaining = region.region_size - self.offset;
                    let len = self.chunk.min(self.read_cap).min(remaining);

                    let started = std::time::Instant::now();
                    self.buf.resize(len, 0);
                    let read = self.handle.read_into(base, &mut self.buf);
                    self.stats
                        .read_ms
                        .set(self.stats.read_ms.get() + started.elapsed().as_secs_f64() * 1000.0);
                    self.offset += len;

                    if read == 0 {
                        self.current = None;
                        self.offset = 0;
                        return Some((base, &[]));
                    }
                    if read < len {
                        self.buf.truncate(read);
                        let result = (base, &self.buf[..read]);
                        self.current = None;
                        self.offset = 0;
                        return Some(result);
                    }
                    self.buf.truncate(read);
                    return Some((base, &self.buf));
                }
                self.current = None;
                self.offset = 0;
            }

            self.current = Some(self.next_passing_region()?);
            self.offset = 0;
        }
    }

    /// Reports whether `addr` belongs to a committed, readable mapping.
    pub fn is_readable(&self, addr: usize) -> bool {
        if self.current.as_ref().is_some_and(|region| {
            region.base_address <= addr
                && addr < region.base_address + region.region_size
                && region.is_committed
                && region.is_readable
        }) {
            return true;
        }
        self.handle.regions_from(addr).next().is_some_and(|region| {
            region.base_address <= addr && region.is_committed && region.is_readable
        })
    }

    /// Reads a bounded contiguous span starting at `addr`.
    pub fn read_at(&self, addr: usize, max_len: usize) -> Option<(usize, Vec<u8>)> {
        let read_len = self.read_cap.min(max_len);
        let mut buf = vec![0u8; read_len];
        let started = std::time::Instant::now();
        let read = self.handle.read_into(addr, &mut buf);
        self.stats
            .read_ms
            .set(self.stats.read_ms.get() + started.elapsed().as_secs_f64() * 1000.0);

        if read == 0 {
            return Some((addr, Vec::new()));
        }
        buf.truncate(read);
        Some((addr + read, buf))
    }

    pub fn stats(&self) -> RegionStats {
        self.stats.snapshot()
    }
}

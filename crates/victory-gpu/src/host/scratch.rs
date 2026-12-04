//! Scratch, shared-resident, and list-upload buffer pools.

use super::*;

/// One in [`ALIVE`]`[0]` while it lives (a host list), and one in
/// [`LISTS`]`[3]` until it is first reset.
pub(super) struct Counted {
    /// Not reset since it was made.
    pub(super) fresh: std::sync::atomic::AtomicBool,
    /// The list has a prelude of its own (counted in [`OWN_PRELUDES`]).
    pub(super) prelude: std::sync::atomic::AtomicBool,
}

/// Host lists alive that have a prelude of their own (an allocator and a
/// list: [`preludes`] off), for the memory line's command memory.
pub(crate) static OWN_PRELUDES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Counted {
    pub(super) fn new() -> Counted {
        ALIVE[0].fetch_add(1, Ordering::Relaxed);
        LISTS[3].fetch_add(1, Ordering::Relaxed);
        Counted {
            fresh: std::sync::atomic::AtomicBool::new(true),
            prelude: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// The list made a prelude of its own.
    pub(super) fn has_prelude(&self) {
        if !self.prelude.swap(true, Ordering::Relaxed) {
            OWN_PRELUDES.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The list is reset: it is in use.
    pub(super) fn used(&self) {
        if self.fresh.swap(false, Ordering::Relaxed) {
            LISTS[3].fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        ALIVE[0].fetch_sub(1, Ordering::Relaxed);
        if *self.prelude.get_mut() {
            OWN_PRELUDES.fetch_sub(1, Ordering::Relaxed);
        }
        self.used();
    }
}

/// A chunk of upload memory for lists' scratch data: the buffer, its
/// mapping.
pub(super) struct Chunk {
    pub(super) buffer: ID3D12Resource,
    pub(super) data: usize,
}

// SAFETY: a D3D12 resource (free-threaded) and its persistent mapping,
// written only by the list that holds the chunk.
unsafe impl Send for Chunk {}

/// Upload chunks handed out front to back: the chunks (each with its
/// bytes), the one in use and the bytes used in it.
#[derive(Default)]
pub(super) struct Scratch {
    pub(super) chunks: Vec<(Chunk, u64)>,
    pub(super) current: usize,
    pub(super) used: u64,
}

// SAFETY: the chunk pointers are persistent mappings of upload buffers.
unsafe impl Send for Scratch {}

impl Drop for Scratch {
    fn drop(&mut self) {
        give_chunks(std::mem::take(&mut self.chunks));
    }
}

pub(super) const SCRATCH_CHUNK: u64 = 4 << 20;
/// A list's first chunk when the chunks are shared ([`scratch_pool`]): most
/// lists put a few constants or a rectangle's corners there, and every
/// list that did took 4 MiB of the PC's memory for it.
pub(super) const SCRATCH_FIRST: u64 = 256 << 10;
pub(super) const SPARE_MOST: u64 = 64 << 20;
pub(super) const SPARE_KEPT: u64 = 256 << 20;

/// A list's scratch chunk after its first, in bytes (`VICTORY_SCRATCH_CHUNK_KB`,
/// [`SCRATCH_CHUNK`] by default; 256 KiB to 16 MiB, in 64 KiB steps). From
/// eikkapine/victory-amd: with indirect batches trusted
/// (`VICTORY_BATCH_TRUST`) more submissions are in the air and the memory
/// they hold grew until chunks went 4 -> 1 MiB: then 26.2 -> 29.6 fps there.
pub(super) fn scratch_chunk() -> u64 {
    static BYTES: OnceLock<u64> = OnceLock::new();
    *BYTES.get_or_init(|| {
        std::env::var("VICTORY_SCRATCH_CHUNK_KB")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map_or(SCRATCH_CHUNK, |kb| (kb << 10).clamp(SCRATCH_FIRST, 16 << 20).next_multiple_of(64 << 10))
    })
}


/// Whether lists share their scratch chunks: a list takes a chunk when it
/// first needs one, a small one first, and gives all of them back when it
/// is reset or dropped, for the next list. Before, a list kept every chunk
/// it ever took (4 MiB each) for as long as it lived, used or not, and the
/// host lists of held submissions, which live for one submission, each
/// made theirs anew: some 57 upload buffers of 4 MiB made, zeroed and
/// freed per frame of gameplay (run 60).
/// `VICTORY_SCRATCH_POOL=0`: chunks of 4 MiB kept by their list, as before.
pub(super) const fn scratch_pool() -> bool {
    true
}

/// Things of some sizes that nothing holds now, kept for whoever next asks
/// for one of the same size.
pub(super) struct Spare<T> {
    pub(super) kept: Vec<(T, u64)>,
    pub(super) bytes: u64,
}

impl<T> Spare<T> {
    pub(super) const fn new() -> Self {
        Spare { kept: Vec::new(), bytes: 0 }
    }

    /// A kept thing of `size` bytes, the one given last.
    pub(super) fn take(&mut self, size: u64) -> Option<T> {
        let at = self.kept.iter().rposition(|(_, s)| *s == size)?;
        self.bytes -= size;
        Some(self.kept.remove(at).0)
    }

    /// Keeps `thing` (`size` bytes) unless that takes the kept bytes past
    /// `most`: then it comes back.
    pub(super) fn give(&mut self, thing: T, size: u64, most: u64) -> Option<T> {
        if self.bytes + size > most {
            return Some(thing);
        }
        self.bytes += size;
        self.kept.push((thing, size));
        None
    }
}

/// Scratch chunks no list holds.
pub(super) static SPARE: Mutex<Spare<Chunk>> = Mutex::new(Spare::new());

/// A scratch chunk of `size` bytes: one kept ([`SPARE`]) or a new one.
pub(super) fn take_chunk(host: &Host, size: u64) -> Option<Chunk> {
    if scratch_pool()
        && let Some(chunk) = SPARE.lock().unwrap_or_else(|e| e.into_inner()).take(size)
    {
        ALIVE[3].fetch_sub(1, Ordering::Relaxed);
        ALIVE[4].fetch_sub(size, Ordering::Relaxed);
        ALIVE[5].fetch_add(1, Ordering::Relaxed);
        return Some(chunk);
    }
    let (buffer, data) = host.upload_buffer(size)?;
    name(&buffer, || "list scratch".into());
    ALIVE[1].fetch_add(1, Ordering::Relaxed);
    ALIVE[2].fetch_add(size, Ordering::Relaxed);
    Some(Chunk {
        buffer,
        data: data as usize,
    })
}

/// A list is done with `chunks` (it was reset after its submissions ran,
/// or dropped): kept for the next list, or freed past [`SPARE_MOST`] and
/// without the pool.
pub(super) fn give_chunks(chunks: Vec<(Chunk, u64)>) {
    if chunks.is_empty() {
        return;
    }
    let mut freed = Vec::new();
    {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        for (chunk, size) in chunks {
            let back = if scratch_pool() {
                // (Under the commit's low line, `crate::commit`, the fewer.)
                // (With little physical memory free as well, [`idle_short`].)
                let keep = keep_freed() && !crate::residency::limited_host_ram() && !crate::commit::low() && !idle_short();
                let limit = if keep { SPARE_KEPT } else { SPARE_MOST };
                spare.give(chunk, size, limit)
            } else {
                Some(chunk)
            };
            match back {
                None => {
                    ALIVE[3].fetch_add(1, Ordering::Relaxed);
                    ALIVE[4].fetch_add(size, Ordering::Relaxed);
                }
                Some(chunk) => {
                    ALIVE[1].fetch_sub(1, Ordering::Relaxed);
                    ALIVE[2].fetch_sub(size, Ordering::Relaxed);
                    freed.push(chunk);
                }
            }
        }
    }
    // Freed outside the lock.
    drop(freed);
}

/// Whether the scratch chunks kept idle follow what the PC has left
/// (`VICTORY_SCRATCH_BY_COMMIT`, on; 0: as before). From MTrv0's
/// VIctory-AMD-UM 2bfe631: [`SPARE_KEPT`] is 1 GiB of upload memory, and
/// it stayed kept whatever was left; below the commit's low line only new
/// chunks were refused, those already kept stayed. Here also while the
/// PC's physical memory is short ([`crate::commit::ram_short`]): with 62 GB
/// of commit the commit lines are never crossed on a 32 GB PC, its RAM is
/// what runs out. While short, [`SPARE_MOST`] is kept, as with
/// `VICTORY_KEEP_FREED=0`.
fn scratch_by_commit() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SCRATCH_BY_COMMIT").is_none_or(|v| v != "0"))
}

/// Whether the PC has little memory left for what is kept idle on it now
/// ([`scratch_by_commit`]).
pub(super) fn idle_short() -> bool {
    scratch_by_commit() && (crate::commit::low() || crate::commit::ram_short())
}

/// Since the start: times the scratch chunks kept idle were cut to
/// [`SPARE_MOST`] ([`idle_short`]), and the bytes let go.
pub(crate) static SCRATCH_CUT: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Lets go of the scratch chunks kept idle past `most` bytes, the ones
/// given first (a list takes the one given last).
pub(super) fn trim_spare_chunks_to(most: u64) {
    let freed: Vec<(Chunk, u64)> = {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let mut over = spare.bytes.saturating_sub(most);
        if over == 0 {
            return;
        }
        let mut count = 0;
        for (_, size) in &spare.kept {
            if over == 0 {
                break;
            }
            over = over.saturating_sub(*size);
            count += 1;
        }
        let freed: Vec<(Chunk, u64)> = spare.kept.drain(..count).collect();
        spare.bytes -= freed.iter().map(|(_, s)| *s).sum::<u64>();
        freed
    };
    let count = freed.len() as u64;
    let bytes: u64 = freed.iter().map(|(_, s)| *s).sum();
    ALIVE[1].fetch_sub(count, Ordering::Relaxed);
    ALIVE[2].fetch_sub(bytes, Ordering::Relaxed);
    ALIVE[3].fetch_sub(count, Ordering::Relaxed);
    ALIVE[4].fetch_sub(bytes, Ordering::Relaxed);
    let n = SCRATCH_CUT[0].fetch_add(1, Ordering::Relaxed) + 1;
    let total = SCRATCH_CUT[1].fetch_add(bytes, Ordering::Relaxed) + bytes;
    drop(freed);
    if most > 0 && (n <= 8 || n.is_power_of_two()) {
        tracing::info!(
            times = n,
            let_go_mb = bytes >> 20,
            let_go_total_mb = total >> 20,
            ram_free_mb = crate::commit::ram_left().map_or(0, |b| b >> 20),
            commit_left_mb = crate::commit::headroom().map_or(0, |b| b >> 20),
            "the PC's memory is short: idle scratch memory cut to {} MB (VICTORY_SCRATCH_BY_COMMIT)",
            most >> 20
        );
    }
}

/// Whether an allocation the host refused is tried once more after what
/// is kept idle was let go (`VICTORY_SHED_RETRY=1`; off: refused at once, as
/// before). From MTrv0's VIctory-AMD-UM 2bfe631.
fn shed_retry() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SHED_RETRY").is_some_and(|v| v == "1"))
}

/// Since the start: allocations refused for which idle memory was let go
/// ([`shed_idle`]), and the bytes of it.
pub(crate) static SHED: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// The host refused `bytes` for `what` (title memory at the commit limit, a
/// buffer or a list of ours): lets go of what nothing holds, the scratch
/// chunks kept for the next list ([`SPARE`]) and every empty block of the
/// texture and staging pools, and says whether the caller should try once
/// more (`VICTORY_SHED_RETRY=1`). A refusal ended the session before: a
/// null to the title, which faults on it, or [`fail`]. Nothing in use is
/// touched; the next second's sweep sets the pools' rules again.
pub fn shed_idle(what: &str, bytes: u64) -> bool {
    if !shed_retry() {
        return false;
    }
    let before = ALIVE[4].load(Ordering::Relaxed);
    trim_spare_chunks_to(0);
    let chunks = before.saturating_sub(ALIVE[4].load(Ordering::Relaxed));
    let blocks = crate::pool::shed();
    let n = SHED[0].fetch_add(1, Ordering::Relaxed) + 1;
    SHED[1].fetch_add(chunks + blocks, Ordering::Relaxed);
    if n <= 16 || n.is_power_of_two() {
        tracing::warn!(
            times = n,
            asked = bytes,
            scratch_chunks_let_go = chunks,
            empty_blocks_let_go = blocks,
            "the host refused memory for {what}: idle memory let go and the allocation tried once more (VICTORY_SHED_RETRY)"
        );
    }
    true
}


/// Lets go of the scratch chunks kept idle, when the system is short of
/// memory (`VICTORY_RESIDENCY=1`, [`crate::residency::pressured`]).
pub(super) fn trim_spare_chunks() {
    let freed: Vec<(Chunk, u64)> = {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        if spare.kept.is_empty() {
            Vec::new()
        } else {
            spare.bytes = 0;
            std::mem::take(&mut spare.kept)
        }
    };
    if !freed.is_empty() {
        let count = freed.len() as u64;
        let bytes: u64 = freed.iter().map(|(_, s)| *s).sum();
        ALIVE[1].fetch_sub(count, Ordering::Relaxed);
        ALIVE[2].fetch_sub(bytes, Ordering::Relaxed);
        ALIVE[3].fetch_sub(count, Ordering::Relaxed);
        ALIVE[4].fetch_sub(bytes, Ordering::Relaxed);
        drop(freed);
    }
    let freed_shared = {
        let mut spare = SHARED_RESIDENT_SPARE.lock().unwrap_or_else(|e| e.into_inner());
        spare.bytes = 0;
        std::mem::take(&mut spare.kept)
    };
    drop(freed_shared);
    for pool in &LIST_UPLOAD_SPARE {
        let freed_up = {
            let mut spare = pool.lock().unwrap_or_else(|e| e.into_inner());
            spare.bytes = 0;
            std::mem::take(&mut spare.kept)
        };
        drop(freed_up);
    }
    let freed_plane = {
        let mut spare = PLANE_UPLOAD_SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let keep_floor = if crate::hwrt::active() && !crate::residency::pressured() {
            PLANE_UPLOAD_MOST_PRESSED
        } else {
            0
        };
        if keep_floor == 0 {
            spare.bytes = 0;
            std::mem::take(&mut spare.kept)
        } else {
            let mut over = spare.bytes.saturating_sub(keep_floor);
            let mut count = 0usize;
            for (_, size) in &spare.kept {
                if over == 0 {
                    break;
                }
                over = over.saturating_sub(*size);
                count += 1;
            }
            let drained: Vec<(Chunk, u64)> = spare.kept.drain(..count).collect();
            spare.bytes -= drained.iter().map(|(_, s)| *s).sum::<u64>();
            drained
        }
    };
    drop(freed_plane);
}

/// Dedicated power-of-2 bucketed upload pool for [`HostList::plane_upload`]
/// (used by `crate::hwrt` for BLAS staging chunks and TLAS remap tables).
/// Kept separate from [`SPARE`] so odd-sized BLAS staging buffers never evict
/// normal command-list scratch chunks or miss exact-size pool lookups.
pub(super) static PLANE_UPLOAD_SPARE: Mutex<Spare<Chunk>> = Mutex::new(Spare::new());
pub(super) const PLANE_UPLOAD_MAX_ONE: u64 = 16 << 20;
pub(super) const PLANE_UPLOAD_MOST: u64 = 64 << 20;
pub(super) const PLANE_UPLOAD_MOST_LIMITED: u64 = 32 << 20;
pub(super) const PLANE_UPLOAD_MOST_LOW: u64 = 16 << 20;
pub(super) const PLANE_UPLOAD_MOST_PRESSED: u64 = 8 << 20;

pub(super) fn plane_upload_bucket(size: u64) -> u64 {
    if size > 0 && size <= PLANE_UPLOAD_MAX_ONE {
        size.max(4096).next_power_of_two()
    } else {
        size
    }
}

pub(super) fn plane_upload_limit(limited: bool, commit_low: bool, pressed: bool) -> u64 {
    if pressed {
        PLANE_UPLOAD_MOST_PRESSED
    } else if commit_low {
        PLANE_UPLOAD_MOST_LOW
    } else if limited {
        PLANE_UPLOAD_MOST_LIMITED
    } else {
        PLANE_UPLOAD_MOST
    }
}

pub(super) fn take_plane_upload(host: &Host, size: u64) -> Option<(Chunk, u64)> {
    let alloc = plane_upload_bucket(size);
    if alloc <= PLANE_UPLOAD_MAX_ONE
        && scratch_pool()
        && let Some(chunk) = PLANE_UPLOAD_SPARE.lock().unwrap_or_else(|e| e.into_inner()).take(alloc)
    {
        ALIVE[5].fetch_add(1, Ordering::Relaxed);
        return Some((chunk, alloc));
    }
    let (buffer, data) = host.later_upload_buffer(alloc)?;
    name(&buffer, || "hwrt plane upload".into());
    Some((Chunk { buffer, data: data as usize }, alloc))
}

pub(super) fn give_plane_uploads(chunks: Vec<(Chunk, u64)>) {
    if chunks.is_empty() {
        return;
    }
    // Under `commit::low()` (<8 GiB left), reduce cap to 16 MiB; even under
    // `commit::pressed()` (valve engaged), keep an 8 MiB spare floor so TLAS
    // remap tables and small BLAS staging chunks stay pooled instead of
    // churning allocations on every TLAS build. Drop to 0 only under
    // `residency::pressured()`.
    let can_keep = scratch_pool() && !crate::residency::pressured();
    let limit = plane_upload_limit(
        crate::residency::limited_host_ram(),
        crate::commit::low(),
        crate::commit::pressed(),
    );
    let mut freed = Vec::new();
    if can_keep {
        let mut spare = PLANE_UPLOAD_SPARE.lock().unwrap_or_else(|e| e.into_inner());
        for (chunk, alloc) in chunks {
            if alloc <= PLANE_UPLOAD_MAX_ONE && references(&chunk.buffer) == 1 {
                if let Some(rejected) = spare.give(chunk, alloc, limit) {
                    freed.push(rejected);
                }
            } else {
                freed.push(chunk);
            }
        }
    } else {
        freed.extend(chunks.into_iter().map(|(c, _)| c));
    }
    drop(freed);
}

pub(super) static SHARED_RESIDENT_SPARE: Mutex<Spare<Chunk>> = Mutex::new(Spare::new());
pub(super) const SHARED_SPARE_MIN_BUCKET: u64 = 64 << 10;
pub(super) const SHARED_SPARE_MAX_ONE: u64 = 8 << 20;
pub(super) const SHARED_SPARE_MOST: u64 = 128 << 20;
pub(super) const SHARED_SPARE_MOST_LIMITED: u64 = 64 << 20;
pub(super) const SHARED_SPARE_MOST_LOW: u64 = 16 << 20;

pub(super) fn shared_spare_limit(limited: bool) -> u64 {
    if limited { SHARED_SPARE_MOST_LIMITED } else { SHARED_SPARE_MOST }
}

pub(super) fn shared_spare_limit_for(limited: bool, commit_low: bool) -> u64 {
    if commit_low { SHARED_SPARE_MOST_LOW } else { shared_spare_limit(limited) }
}

pub(super) fn shared_bucket_for(size: u64, nvidia_mode: bool) -> u64 {
    if nvidia_mode && size > 0 && size <= SHARED_SPARE_MAX_ONE {
        size.max(SHARED_SPARE_MIN_BUCKET).next_power_of_two()
    } else {
        size
    }
}

pub(crate) fn take_shared_buffer(host: &Host, size: u64, zero: bool) -> Option<(ID3D12Resource, *mut u8)> {
    let alloc = shared_bucket_for(size, victory_shader::emit::nvidia_mode());
    if alloc <= SHARED_SPARE_MAX_ONE
        && let Some(chunk) = SHARED_RESIDENT_SPARE.lock().unwrap_or_else(|e| e.into_inner()).take(alloc)
    {
        let data = chunk.data as *mut u8;
        if zero && size > 0 {
            // SAFETY: persistent mapping of `alloc >= size` bytes owned exclusively here.
            unsafe { std::ptr::write_bytes(data, 0, size as usize) };
        }
        return Some((chunk.buffer, data));
    }
    host.shared_buffer(alloc)
}

pub(crate) fn give_shared_buffer(buffer: ID3D12Resource, data: *mut u8, size: u64) {
    let alloc = shared_bucket_for(size, victory_shader::emit::nvidia_mode());
    if alloc == 0 || alloc > SHARED_SPARE_MAX_ONE || crate::residency::pressured() || crate::commit::pressed() {
        return;
    }
    let limit = shared_spare_limit_for(crate::residency::limited_host_ram(), crate::commit::low());
    let chunk = Chunk { buffer, data: data as usize };
    let back = SHARED_RESIDENT_SPARE.lock().unwrap_or_else(|e| e.into_inner()).give(chunk, alloc, limit);
    drop(back);
}

/// Pooled list upload buffers (`HostList::upload`), indexed by `[0]` upload
/// heap (`Host::upload_buffer`) and `[1]` later shared buffer
/// (`Host::later_shared_buffer`).
pub(super) static LIST_UPLOAD_SPARE: [Mutex<Spare<Chunk>>; 2] = [Mutex::new(Spare::new()), Mutex::new(Spare::new())];
pub(super) const LIST_UPLOAD_MAX_ONE: u64 = 4 << 20;
pub(super) const LIST_UPLOAD_MOST: u64 = 64 << 20;
pub(super) const LIST_UPLOAD_MOST_LIMITED: u64 = 32 << 20;
pub(super) const LIST_UPLOAD_MOST_LOW: u64 = 16 << 20;

pub(super) fn list_upload_limit(limited: bool) -> u64 {
    if limited { LIST_UPLOAD_MOST_LIMITED } else { LIST_UPLOAD_MOST }
}

pub(super) fn list_upload_limit_for(limited: bool, commit_low: bool) -> u64 {
    if commit_low { LIST_UPLOAD_MOST_LOW } else { list_upload_limit(limited) }
}

pub(super) fn take_list_upload(host: &Host, size: u64, shared: bool) -> Option<(ID3D12Resource, *mut u8, u64, bool)> {
    if size <= LIST_UPLOAD_MAX_ONE {
        let alloc = size.max(4096).next_power_of_two();
        if let Some(chunk) = LIST_UPLOAD_SPARE[usize::from(shared)]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take(alloc)
        {
            return Some((chunk.buffer, chunk.data as *mut u8, alloc, true));
        }
        let (buffer, data) = if shared {
            host.later_shared_buffer(alloc)?
        } else {
            host.upload_buffer(alloc)?
        };
        return Some((buffer, data, alloc, true));
    }
    let (buffer, data) = if shared {
        host.later_shared_buffer(size)?
    } else {
        host.upload_buffer(size)?
    };
    Some((buffer, data, size, false))
}

pub(super) fn give_list_uploads(uploads: &mut Vec<HeldUpload>) {
    if uploads.is_empty() {
        return;
    }
    let can_keep = !crate::residency::pressured() && !crate::commit::pressed();
    let limit = list_upload_limit_for(crate::residency::limited_host_ram(), crate::commit::low());
    let mut freed: Vec<ID3D12Resource> = Vec::new();
    let mut by_kind: [Vec<(Chunk, u64)>; 2] = [Vec::new(), Vec::new()];
    for u in uploads.drain(..) {
        if can_keep
            && let Some(shared) = u.pool
            && u.size <= LIST_UPLOAD_MAX_ONE
            && references(&u.buffer) == 1
        {
            by_kind[usize::from(shared)].push((Chunk { buffer: u.buffer, data: u.data }, u.size));
        } else {
            freed.push(u.buffer);
        }
    }
    for (kind, items) in by_kind.into_iter().enumerate() {
        if items.is_empty() {
            continue;
        }
        let mut spare = LIST_UPLOAD_SPARE[kind].lock().unwrap_or_else(|e| e.into_inner());
        for (chunk, size) in items {
            if let Some(rejected) = spare.give(chunk, size, limit) {
                freed.push(rejected.buffer);
            }
        }
    }
    drop(freed);
}

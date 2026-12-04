//! The PC's commit headroom, and what the layer's caches do about it
//! (`VICTORY_COMMIT_VALVE`, on; `0`: caches go by free memory and the card's
//! budget alone, as before).
//!
//! Everything the layer holds counts against the PC's commit limit (its
//! memory plus the page file), the card's own memory too: on the RX 9070
//! XT's driver 1 GiB of buffers in the card's own memory raised the
//! process's private bytes by 1,026 MB and the PC's commit charge by 1,033
//! MB (`tests/allocator_memory.rs`, `commit_by_heap_kind`). When nothing is
//! left to commit every allocation fails, the title's too:
//! play-20261128-120507 had 216 MB left (ours 29,147 MB private, the rest
//! taken by other programs), and the title's file reads then failed with
//! ERROR_NO_SYSTEM_RESOURCES 995 times. Free physical memory says nothing of
//! it: that run had 43 GB free afterwards.
//!
//! The sweep samples the headroom once a second ([`sample`]):
//! - under [`LOW`] (8 GiB; `VICTORY_COMMIT_LOW_MB`) the host textures keep
//!   what is idle for 30 s at most instead of ten minutes; two empty blocks
//!   of textures stay instead of up to 64 (2 GB of blocks of 32 MiB), one of
//!   staging buffers instead of 8 (512 MB), spare scratch chunks up to 128
//!   MB instead of 1 GiB, 16 spare batch buffers instead of 64;
//! - under the floor (4 GiB; `VICTORY_COMMIT_FLOOR_MB`; left again 2 GiB
//!   above it) the valve ([`pressed`], [`valve`]) lets go of every cache
//!   that can be made again: idle windows of title memory and staging
//!   buffers after 2 s, idle host textures after 3 s, every empty block,
//!   spare scratch chunks and batch buffers, finished preludes, the
//!   translating threads' caches of views, and the heap's free pages. It
//!   says so once ([`valve`]), then counts in the memory line.
//!
//! Over the low line nothing changes: kept caches save making and filling
//! things again (a texture remade is an upload; a window, a copy of up to 4
//! MiB), and the valve only acts when the alternative is a failed
//! allocation.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

const MIB: u64 = 1 << 20;

/// Whether the headroom is looked at (`VICTORY_COMMIT_VALVE`; `0`: not).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_COMMIT_VALVE").is_none_or(|v| v != "0"))
}

/// A size in MiB from `name`, or `default` bytes.
fn mib_setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(default, |mb| mb * MIB)
}

/// Under this much commit left the caches of the card's memory keep less
/// (`VICTORY_COMMIT_LOW_MB`, 8192).
pub(crate) const LOW: u64 = 8 << 30;

fn low_line() -> u64 {
    static BYTES: OnceLock<u64> = OnceLock::new();
    *BYTES.get_or_init(|| mib_setting("VICTORY_COMMIT_LOW_MB", LOW))
}

/// Under this much commit left the valve lets go of everything that can be
/// made again (`VICTORY_COMMIT_FLOOR_MB`, 2048). Lowered from 4 GiB so a 32 GB
/// PC with ~3-5 GiB commit left does not trip and stay locked for the whole run.
pub(crate) const FLOOR: u64 = 2 << 30;

fn floor() -> u64 {
    static BYTES: OnceLock<u64> = OnceLock::new();
    *BYTES.get_or_init(|| mib_setting("VICTORY_COMMIT_FLOOR_MB", FLOOR))
}

/// The valve lets go again only this far above the floor: a value near the
/// floor does not engage it every second, while 1 GiB (instead of 2 GiB)
/// allows release once a sweep frees headroom.
const AGAIN: u64 = 1 << 30;

/// The last sample: commit left in bytes (`u64::MAX`: none yet).
static HEADROOM: AtomicU64 = AtomicU64::new(u64::MAX);
static PRESSED: AtomicBool = AtomicBool::new(false);
static LOW_NOW: AtomicBool = AtomicBool::new(false);
/// The last sample: the PC's physical memory free in bytes (`u64::MAX`: none yet).
static RAM_LEFT: AtomicU64 = AtomicU64::new(u64::MAX);
/// Under [`ram_line`] at the last sample, and until [`AGAIN`] above it.
static RAM_SHORT: AtomicBool = AtomicBool::new(false);

/// Under this much free physical memory what is kept idle on the PC's
/// memory follows it, as with commit under [`LOW`] (`VICTORY_SCRATCH_RAM_MB`,
/// 3072). A PC of 32 GB with a page file as big has some 20 GB of commit
/// left while the title runs, and none of the commit lines is ever crossed
/// there; its physical memory is what runs out (99 % in use).
fn ram_line() -> u64 {
    static BYTES: OnceLock<u64> = OnceLock::new();
    *BYTES.get_or_init(|| mib_setting("VICTORY_SCRATCH_RAM_MB", 3 << 30))
}

/// The commit left and the physical memory free, in bytes, from Windows.
fn memory_left() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some((m.ullAvailPageFile, m.ullAvailPhys))
}

/// Whether the valve is engaged after a sample of `left` bytes, it having
/// been `was`: under `floor`, and until `floor` + [`AGAIN`].
fn next_pressed(was: bool, left: u64, floor: u64) -> bool {
    if was {
        left < floor + AGAIN
    } else {
        left < floor
    }
}

/// Samples the commit left (the sweep, once a second). A failed query keeps
/// the last state.
pub(crate) fn sample() {
    if !on() {
        return;
    }
    let Some((left, ram)) = memory_left() else {
        return;
    };
    HEADROOM.store(left, Relaxed);
    LOW_NOW.store(left < low_line(), Relaxed);
    RAM_LEFT.store(ram, Relaxed);
    let ram_was = RAM_SHORT.load(Relaxed);
    RAM_SHORT.store(next_pressed(ram_was, ram, ram_line()), Relaxed);
    let was = PRESSED.load(Relaxed);
    let now = next_pressed(was, left, floor());
    if now != was {
        PRESSED.store(now, Relaxed);
        if !now {
            tracing::info!("commit valve released: {} MB left to commit", left / MIB);
        }
    }
}

/// The commit left at the last sample, in bytes.
pub(crate) fn headroom() -> Option<u64> {
    let left = HEADROOM.load(Relaxed);
    (left != u64::MAX).then_some(left)
}

/// Under [`LOW`]: the caches of the card's memory keep less.
pub(crate) fn low() -> bool {
    on() && LOW_NOW.load(Relaxed)
}

/// The PC's physical memory free at the last sample, in bytes.
pub(crate) fn ram_left() -> Option<u64> {
    let left = RAM_LEFT.load(Relaxed);
    (left != u64::MAX).then_some(left)
}

/// Under [`ram_line`] (until [`AGAIN`] above it): little physical memory free.
pub(crate) fn ram_short() -> bool {
    on() && RAM_SHORT.load(Relaxed)
}

/// Under the floor: everything that can be made again goes ([`valve`]).
pub(crate) fn pressed() -> bool {
    on() && PRESSED.load(Relaxed)
}

/// The longest a cache of the card's memory keeps something idle, in
/// milliseconds, given what it would keep it for (`kept`): 30 s under
/// [`LOW`], 10 s under the floor (3 s evicted active flight textures while
/// VRAM was only 66% full).
pub(crate) fn card_idle_ms(kept: u64) -> u64 {
    if pressed() {
        kept.min(10_000)
    } else if low() {
        kept.min(30_000)
    } else {
        kept
    }
}

/// Engagements of the valve since the start, sweeps it let go at, and the
/// private bytes the process had less right after them (a sum; what goes on
/// the sweep's thread afterwards is not in it).
static ENGAGED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The heap was last compacted then ([`crate::host::now_ms`]).
static COMPACTED_AT: AtomicU64 = AtomicU64::new(0);
/// The valve was engaged at the last sweep.
static WAS_ENGAGED: AtomicBool = AtomicBool::new(false);

/// The process's private bytes.
fn private_bytes() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    c.PagefileUsage as u64
}

/// Gives the process heap's free pages back (`HeapCompact`), at most every
/// ten seconds: our own allocations are a few gigabytes of small blocks,
/// and what was freed of them stays committed in the heap's segments.
fn compact_heap() {
    let now = crate::host::now_ms();
    let last = COMPACTED_AT.load(Relaxed);
    if last != 0 && now < last + 10_000 {
        return;
    }
    COMPACTED_AT.store(now.max(1), Relaxed);
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
    // SAFETY: the process heap, which lives as long as the process; the
    // call only walks it under its own lock.
    unsafe { HeapCompact(GetProcessHeap(), 0) };
}

/// Each sweep while [`pressed`]: `release` lets go of the caches the
/// caller owns; then the heap's free pages. Said once when the valve first
/// engages, with what it gave back.
pub(crate) fn valve(release: impl FnOnce()) {
    if !pressed() {
        WAS_ENGAGED.store(false, Relaxed);
        return;
    }
    let before = private_bytes();
    release();
    compact_heap();
    let after = private_bytes();
    let given = before.saturating_sub(after);
    ENGAGED[1].fetch_add(1, Relaxed);
    ENGAGED[2].fetch_add(given, Relaxed);
    if !WAS_ENGAGED.swap(true, Relaxed) {
        let n = ENGAGED[0].fetch_add(1, Relaxed) + 1;
        let left = headroom().unwrap_or(0) / MIB;
        if n == 1 {
            tracing::warn!(
                "commit valve (VICTORY_COMMIT_VALVE=0: off): {left} MB left to commit, under the floor of {} MB \
                 (VICTORY_COMMIT_FLOOR_MB): letting go of every cache that can be made again (idle windows and \
                 staging after 2 s, idle host textures after 3 s, empty blocks, spare scratch and batch buffers, \
                 finished preludes, the threads' view caches, the heap's free pages) while under {} MB; this \
                 sweep gave back {} MB private at once (more goes on the sweep's thread); {} MB private now",
                floor() / MIB,
                (floor() + AGAIN) / MIB,
                given / MIB,
                after / MIB,
            );
        } else {
            tracing::info!(
                "commit valve engaged again ({n} times): {left} MB left to commit, {} MB private",
                after / MIB
            );
        }
    }
}

/// For the memory line: the commit left, the lines, and what the valve did.
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
pub(crate) fn line() -> String {
    if !on() {
        return "commit valve off (VICTORY_COMMIT_VALVE=0)".into();
    }
    format!(
        "commit left {} MB (caches of the card's memory keep less under {} MB, the valve lets go of every \
         cache under {} MB); valve engaged {} times, at {} sweeps, {} MB given back at once",
        headroom().map_or(0, |b| b / MIB),
        low_line() / MIB,
        floor() / MIB,
        ENGAGED[0].load(Relaxed),
        ENGAGED[1].load(Relaxed),
        ENGAGED[2].load(Relaxed) / MIB,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn the_valve_engages_under_the_floor_and_lets_go_above_it_with_room() {
        let floor = 2 * GIB;
        assert!(!next_pressed(false, 3 * GIB, floor));
        assert!(!next_pressed(false, floor, floor));
        assert!(next_pressed(false, floor - 1, floor));
        // Engaged: stays so until 1 GiB above the floor (3 GiB).
        assert!(next_pressed(true, 2 * GIB + (512 << 20), floor));
        assert!(next_pressed(true, 3 * GIB - 1, floor));
        assert!(!next_pressed(true, 3 * GIB, floor));
    }
}

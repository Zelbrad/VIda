//! What the title's sound needs at once, kept in the PC's memory
//! (`VICTORY_KEEP_AUDIO_IN_RAM=1`; added 2026-11-30).
//!
//! The title's audio mixer stopped for 1.3-2.0 s at a time, several times a
//! minute (the mixer watch, L2 run of 2026-11-30 20:04): found each time on
//! a load of its own code or of its 16-bit sound data (`movzx esi, word
//! [rcx]`, title+0x4e65029; `movsx r10d, word [rcx]`, title+0x4e64497; a
//! `sub rsp` at title+0x35034, a fetch of its code), having run 0 % of the
//! gap, and taking the watch's suspension only when it ended: page faults
//! that waited. With the title's own memory, the card's 9 GB of the PC's
//! memory and other programs on a 32 GB PC, Windows trims the process and
//! pages; a fault then waits for a free page or the page file.
//!
//! So the sound's memory is locked into the working set ([`keep`]): the
//! audio heap's blocks as they are made (the title's 401 MB of sound banks
//! and buffers), the title's image (its code and data) and ours. Each lock
//! first raises the process's working-set minimum by its size (soft limits:
//! Windows trims other processes' pages and ours above the minimum first).
//! `VICTORY_WS_MIN_MB=<n>` raises the minimum by `n` MB more once (default 0).

use std::sync::Mutex;
use std::sync::OnceLock;

/// Whether [`keep`] locks anything (`VICTORY_KEEP_AUDIO_IN_RAM=1`).
pub fn asked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_KEEP_AUDIO_IN_RAM").is_some_and(|v| v == "1"))
}

/// Bytes locked so far, and locks that failed.
static LOCKED: Mutex<(usize, u32)> = Mutex::new((0, 0));

/// Bytes locked into the working set so far, and the locks refused.
pub fn locked() -> (usize, u32) {
    *LOCKED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Raises the working-set minimum by `extra` bytes (soft minimum and
/// maximum), the maximum with it if needed.
#[cfg(windows)]
fn raise_minimum(extra: usize) -> Result<(), u32> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Memory::{
        GetProcessWorkingSetSizeEx, QUOTA_LIMITS_HARDWS_MAX_DISABLE, QUOTA_LIMITS_HARDWS_MIN_DISABLE,
        SetProcessWorkingSetSizeEx,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let (mut min, mut max, mut flags) = (0usize, 0usize, 0u32);
    // SAFETY: this process's pseudo handle; the out parameters are ours.
    unsafe {
        let process = GetCurrentProcess();
        if GetProcessWorkingSetSizeEx(process, &mut min, &mut max, &mut flags) == 0 {
            return Err(GetLastError());
        }
        let min = min.saturating_add(extra);
        let max = max.max(min.saturating_add(256 << 20));
        if SetProcessWorkingSetSizeEx(process, min, max, QUOTA_LIMITS_HARDWS_MIN_DISABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE) == 0 {
            return Err(GetLastError());
        }
    }
    Ok(())
}

/// Locks `len` bytes at `at` into the working set when asked ([`asked`]),
/// raising the minimum first; says why not in the log, once per kind.
#[cfg(windows)]
pub fn keep(at: *const u8, len: usize, what: &'static str) {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Memory::VirtualLock;
    if !asked() || at.is_null() || len == 0 {
        return;
    }
    static EXTRA: OnceLock<()> = OnceLock::new();
    let mut locked = LOCKED.lock().unwrap_or_else(|e| e.into_inner());
    EXTRA.get_or_init(|| {
        let mb: usize = std::env::var("VICTORY_WS_MIN_MB").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        if mb > 0 {
            match raise_minimum(mb << 20) {
                Ok(()) => tracing::info!(mb, "VICTORY_WS_MIN_MB: the working-set minimum raised"),
                Err(error) => tracing::warn!(mb, error, "VICTORY_WS_MIN_MB: the working-set minimum not raised"),
            }
        }
    });
    // Whole pages, and a little for the page tables.
    let pages = (at as usize % 4096 + len).next_multiple_of(4096) + (64 << 10);
    if let Err(error) = raise_minimum(pages) {
        locked.1 += 1;
        tracing::warn!(what, mb = len >> 20, error, "memory not kept in RAM: the working-set minimum was not raised");
        return;
    }
    // SAFETY: committed memory of this process, which stays allocated while
    // locked (a freed block's pages are unlocked by the system).
    if unsafe { VirtualLock(at.cast(), len) } == 0 {
        locked.1 += 1;
        // SAFETY: plain query.
        let error = unsafe { GetLastError() };
        tracing::warn!(what, mb = len >> 20, error, "memory not kept in RAM: VirtualLock refused");
        return;
    }
    locked.0 += len;
    if len >= 1 << 20 {
        tracing::info!(what, mb = len >> 20, total_mb = locked.0 >> 20, "VICTORY_KEEP_AUDIO_IN_RAM: kept in RAM");
    }
}

#[cfg(not(windows))]
pub fn keep(_at: *const u8, _len: usize, _what: &'static str) {}

/// [`keep`] for each section of the mapped image at `base` but the
/// discardable ones (relocations), read from its headers in memory.
#[cfg(windows)]
pub fn keep_image(base: usize, what: &'static str) {
    const DISCARDABLE: u32 = 0x0200_0000;
    if !asked() || base == 0 {
        return;
    }
    // SAFETY: a mapped PE image: its DOS and NT headers and section table
    // are readable at the offsets the format gives.
    unsafe {
        let read32 = |at: usize| (at as *const u32).read_unaligned();
        let read16 = |at: usize| (at as *const u16).read_unaligned();
        let nt = base + read32(base + 0x3c) as usize;
        let sections = read16(nt + 6) as usize;
        let table = nt + 24 + read16(nt + 20) as usize;
        for n in 0..sections.min(96) {
            let s = table + n * 40;
            let (size, rva, flags) = (read32(s + 8) as usize, read32(s + 12) as usize, read32(s + 36));
            if flags & DISCARDABLE == 0 && size > 0 {
                keep((base + rva) as *const u8, size, what);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn keep_image(_base: usize, _what: &'static str) {}

/// The PC's memory now: (load %, available MB) and this process's (working
/// set MB, private MB, page faults so far).
#[cfg(windows)]
pub fn status() -> ((u32, u64), (u64, u64, u32)) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: zeroed records whose sizes are set; this process's handle.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        let mut p: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        p.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut p, p.cb);
        (
            (m.dwMemoryLoad, m.ullAvailPhys >> 20),
            ((p.WorkingSetSize >> 20) as u64, (p.PagefileUsage >> 20) as u64, p.PageFaultCount),
        )
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn a_block_is_locked_and_counted() {
        // SAFETY: test-only switch, set before the first read.
        unsafe { std::env::set_var("VICTORY_KEEP_AUDIO_IN_RAM", "1") };
        let block = vec![1u8; 8 << 20];
        super::keep(block.as_ptr(), block.len(), "test block");
        let (bytes, refused) = super::locked();
        assert_eq!((bytes >= 8 << 20, refused), (true, 0));
        let ((load, avail), (ws, private, _)) = super::status();
        assert!(load <= 100 && avail > 0 && ws > 0 && private > 0);
    }
}

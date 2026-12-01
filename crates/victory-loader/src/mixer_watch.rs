//! Where the title's audio mixer is when it runs late
//! (`VICTORY_MIXER_WATCH=1`; added 2026-11-30 against sound that chops when
//! the frame rate drops).
//!
//! The mixer submits a block of each of its DSP streams every 21.3 ms. When
//! none has come for [`LATE`], it is behind: this suspends it for an instant,
//! up to [`SAMPLES_PER_GAP`] times a gap, and notes where it is (its unwound
//! stack as `module+rva`, the title's own code as `title+rva`) and how much
//! of the gap it spent on a processor. Every 5 s the log has the gaps, the
//! share of them the mixer ran, and the places it was found most often. A
//! mixer found in the kernel's wait functions waits for something; one that
//! ran for most of the gap is short of time; one that ran little and was not
//! waiting was kept off the processors.

use std::collections::HashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, OpenThread, SetThreadPriority, THREAD_GET_CONTEXT,
    THREAD_PRIORITY_TIME_CRITICAL, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};

use crate::crash::locate;
use crate::stacks::frames_of;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: *mut c_void, cycles: *mut u64) -> i32;
}

/// No block for this long: the mixer is late (a block is 21.3 ms).
const LATE: Duration = Duration::from_millis(30);
/// Stacks taken in one gap, at most, and how far apart.
const SAMPLES_PER_GAP: u32 = 6;
const SAMPLE_EVERY: Duration = Duration::from_millis(5);
/// Frames of a stack that make a place.
const PLACE_FRAMES: usize = 8;

/// The mixer's thread id and when it last submitted a block.
pub type MixerLast = fn() -> Option<(u32, Instant)>;

/// Starts the watch when `VICTORY_MIXER_WATCH=1`. `title` is the title's
/// main image (base, size), whose addresses are written `title+rva`.
pub fn start(mixer_last: MixerLast, title: (usize, usize)) {
    if !std::env::var_os("VICTORY_MIXER_WATCH").is_some_and(|v| v == "1") {
        return;
    }
    tracing::info!("VICTORY_MIXER_WATCH: where the title's audio mixer is when it runs late, in the log every 5 s");
    let _ = std::thread::Builder::new()
        .name("victory mixer watch".into())
        .spawn(move || watch(mixer_last, title));
}

fn cycles(thread: HANDLE) -> u64 {
    let mut c = 0;
    // SAFETY: an open thread handle with query rights; writes one u64.
    unsafe { QueryThreadCycleTime(thread, &mut c) };
    c
}

/// Processor cycles a second, measured on this thread spinning 20 ms.
fn cycles_per_second() -> f64 {
    // SAFETY: the pseudo handle of this thread.
    let me = unsafe { GetCurrentThread() };
    let (c0, t0) = (cycles(me), Instant::now());
    while t0.elapsed() < Duration::from_millis(20) {
        std::hint::spin_loop();
    }
    (cycles(me) - c0) as f64 / t0.elapsed().as_secs_f64()
}

/// `title+rva` for the title's code, else [`locate`]'s `module+rva`.
fn place_of(pc: u64, title: (usize, usize)) -> String {
    let pc = pc as usize;
    if pc >= title.0 && pc - title.0 < title.1 {
        format!("title+{:#x}", pc - title.0)
    } else {
        locate(pc)
    }
}

#[derive(Default)]
struct Report {
    gaps: u32,
    longest: Duration,
    /// Wall time of the gaps measured to their end, and the mixer's
    /// processor time in them.
    gap_time: Duration,
    ran: f64,
    samples: u32,
    places: HashMap<String, u32>,
    priorities: HashMap<(i32, i32), u32>,
}

fn watch(mixer_last: MixerLast, title: (usize, usize)) {
    // SAFETY: sets only this thread's priority: above the title's, so it
    // looks on time.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let hz = cycles_per_second();
    let mut opened: Option<(u32, HANDLE)> = None;
    let mut report = Report::default();
    let mut since = Instant::now();
    // The gap being watched: its last block, the mixer's cycles then, the
    // stacks taken and when the last was.
    let mut gap: Option<(Instant, u64, u32, Instant)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(2));
        if let Some((id, last)) = mixer_last() {
            if opened.is_none_or(|(o, _)| o != id) {
                if let Some((_, h)) = opened.take() {
                    // SAFETY: opened below.
                    unsafe { CloseHandle(h) };
                }
                // SAFETY: a thread of this process.
                let h = unsafe {
                    OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, id)
                };
                if !h.is_null() {
                    opened = Some((id, h));
                }
            }
            let Some((_, thread)) = opened else { continue };
            let now = Instant::now();
            match gap {
                Some((at, c0, _, _)) if at != last => {
                    // The gap ended with a block: its length and the
                    // mixer's share of it.
                    let length = last.saturating_duration_since(at);
                    report.longest = report.longest.max(length);
                    report.gap_time += length;
                    report.ran += cycles(thread).saturating_sub(c0) as f64 / hz;
                    gap = None;
                }
                _ => {}
            }
            if now.saturating_duration_since(last) >= LATE {
                let (_, _, taken, at) = *gap.get_or_insert_with(|| {
                    report.gaps += 1;
                    (last, cycles(thread), 0, now - SAMPLE_EVERY)
                });
                if taken < SAMPLES_PER_GAP && now.saturating_duration_since(at) >= SAMPLE_EVERY {
                    let (frames, (priority, base, _)) = frames_of(thread);
                    let place = frames
                        .iter()
                        .take(PLACE_FRAMES)
                        .map(|&pc| place_of(pc, title))
                        .collect::<Vec<_>>()
                        .join(" < ");
                    *report.places.entry(place).or_default() += 1;
                    *report.priorities.entry((priority, base)).or_default() += 1;
                    report.samples += 1;
                    if let Some(g) = &mut gap {
                        g.2 += 1;
                        g.3 = now;
                    }
                }
            }
        }
        if since.elapsed() >= Duration::from_secs(5) {
            if report.gaps > 0 {
                let mut places: Vec<_> = report.places.drain().collect();
                places.sort_by(|a, b| b.1.cmp(&a.1));
                let ran_share = if report.gap_time.is_zero() {
                    0.0
                } else {
                    (report.ran / report.gap_time.as_secs_f64() * 100.0).round()
                };
                tracing::info!(
                    gaps = report.gaps,
                    longest_ms = report.longest.as_millis() as u64,
                    ran_percent = ran_share,
                    samples = report.samples,
                    priorities = ?report.priorities,
                    "audio mixer watch, last 5 s: gaps over 30 ms without a block, the longest, the share of them the mixer ran, stacks taken"
                );
                for (place, n) in places.iter().take(6) {
                    tracing::info!(n, place = place.as_str(), "audio mixer watch: found late at");
                }
            }
            report = Report::default();
            since = Instant::now();
        }
    }
}

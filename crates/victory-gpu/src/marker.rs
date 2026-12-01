//! A key that marks a moment (F4; added 2026-11-30 for trees that vanish for
//! a blink while driving): the frames of the last few seconds go to the log
//! at once, each with what can make something vanish for a frame, so the
//! frame that differs shows ("marker" lines). Per frame: its time, draws
//! run, draws dropped (no host pipeline, or not bound), texture slots given
//! the gray stand-in (and of them, slots that had shown a texture), slots
//! given a null view, title pipelines bound for the first time, host
//! pipelines being made, and textures picked by index waiting for memory.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Draws, mesh dispatches and dispatches dropped since the start.
pub(crate) static DROPS: AtomicU64 = AtomicU64::new(0);
/// Title pipelines bound for the first time since the start.
pub(crate) static FIRST_BINDS: AtomicU64 = AtomicU64::new(0);

/// Frames kept (at 15 fps, 34 s; at 60, 8.5 s).
const KEPT: usize = 512;
/// Seconds of frames a mark writes.
const SECONDS: f32 = 4.0;

#[derive(Clone, Copy)]
struct Frame {
    /// Milliseconds after the first frame seen.
    at_ms: f64,
    ms: f32,
    /// drawn, dropped, gray, gray after a texture, null, first binds.
    counts: [u32; 6],
    making: u32,
    waiting: u32,
}

const NONE: Frame = Frame { at_ms: -1.0, ms: 0.0, counts: [0; 6], making: 0, waiting: 0 };

struct Ring {
    frames: [Frame; KEPT],
    next: usize,
    start: Option<Instant>,
    last: Option<(Instant, [u64; 6])>,
    /// When the last "frame times" line was written (ms after the start).
    summed_ms: f64,
}

static RING: Mutex<Ring> = Mutex::new(Ring { frames: [NONE; KEPT], next: 0, start: None, last: None, summed_ms: 0.0 });

fn counts() -> [u64; 6] {
    let neutral = &crate::descriptor::host::NEUTRAL;
    [
        crate::draw::drawn(),
        DROPS.load(Relaxed),
        neutral[0].load(Relaxed),
        neutral[1].load(Relaxed),
        neutral[2].load(Relaxed),
        FIRST_BINDS.load(Relaxed),
    ]
}

/// Notes a frame shown (called once a present).
pub(crate) fn frame_shown() {
    let now = Instant::now();
    let counts = counts();
    let mut ring = RING.lock().unwrap_or_else(|e| e.into_inner());
    let start = *ring.start.get_or_insert(now);
    if let Some((then, before)) = ring.last {
        let next = ring.next;
        ring.frames[next] = Frame {
            at_ms: (now - start).as_secs_f64() * 1e3,
            ms: (now - then).as_secs_f32() * 1e3,
            counts: std::array::from_fn(|i| counts[i].saturating_sub(before[i]).min(u64::from(u32::MAX)) as u32),
            making: crate::pipeline::making().min(u64::from(u32::MAX)) as u32,
            waiting: crate::draw::HEAP_TEXTURES_WAITING.load(Relaxed).min(u64::from(u32::MAX)) as u32,
        };
        ring.next = (next + 1) % KEPT;
    }
    ring.last = Some((now, counts));
    // Every 10 s, the frame times of the last 10 s ("frame times" lines):
    // the stutter between good frames shows in the 1% low and in how much
    // a frame differs from the one before.
    let at_ms = (now - start).as_secs_f64() * 1e3;
    if at_ms - ring.summed_ms >= SUMMARY_MS {
        ring.summed_ms = at_ms;
        let mut timed: Vec<(f64, f32)> =
            ring.frames.iter().filter(|f| f.at_ms >= 0.0 && f.at_ms >= at_ms - SUMMARY_MS).map(|f| (f.at_ms, f.ms)).collect();
        drop(ring);
        timed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ms: Vec<f32> = timed.into_iter().map(|(_, ms)| ms).collect();
        summary(&ms);
    }
}

/// Time between "frame times" lines, in ms.
const SUMMARY_MS: f64 = 10_000.0;

/// Logs the frame times `ms`, in time order.
fn summary(ms: &[f32]) {
    if ms.len() < 10 {
        return;
    }
    let mut sorted = ms.to_vec();
    sorted.sort_by(f32::total_cmp);
    let at = |p: f32| sorted[((sorted.len() - 1) as f32 * p).round() as usize];
    let mean = ms.iter().sum::<f32>() / ms.len() as f32;
    let jumps: Vec<f32> = ms.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let jump = jumps.iter().sum::<f32>() / jumps.len().max(1) as f32;
    // Frames longer than 1.5x the median: the "one bad frame between good ones".
    let long = ms.iter().filter(|&&m| m > 1.5 * at(0.5)).count();
    tracing::info!(
        frames = ms.len(),
        "frame times, last 10 s: mean {mean:.1} ms ({:.1} fps), median {:.1}, p90 {:.1}, p99 {:.1} (1% low {:.1} fps), \
         mean change from one frame to the next {jump:.1} ms, frames over 1.5x the median {long} ({:.0}%); draw argument \
         snapshots (VICTORY_ARGS_SNAPSHOT {}) since the start: {}; CPU occlusion image views left without their texture \
         (VICTORY_OCCLUSION_FAR {}) since the start: {} given the far stand-in, {} null",
        1000.0 / mean,
        at(0.5),
        at(0.9),
        at(0.99),
        1000.0 / at(0.99),
        100.0 * long as f32 / ms.len() as f32,
        if crate::live::ARGS_SNAPSHOT.get() { "on" } else { "off" },
        crate::draw::SNAPSHOTS.load(Relaxed),
        if crate::live::OCCLUSION_FAR.get() { "on" } else { "off" },
        crate::descriptor::host::OCCLUSION_NULLS[0].load(Relaxed),
        crate::descriptor::host::OCCLUSION_NULLS[1].load(Relaxed),
    );
}

/// Writes the last [`SECONDS`] of frames to the log (the F4 key).
pub(crate) fn mark() {
    let (frames, now_ms) = {
        let ring = RING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(start) = ring.start else { return };
        let now_ms = start.elapsed().as_secs_f64() * 1e3;
        let mut frames: Vec<Frame> = (0..KEPT)
            .map(|i| ring.frames[(ring.next + i) % KEPT])
            .filter(|f| f.at_ms >= 0.0 && f.at_ms >= now_ms - f64::from(SECONDS) * 1e3)
            .collect();
        frames.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
        (frames, now_ms)
    };
    let median = |i: usize| {
        let mut v: Vec<u32> = frames.iter().map(|f| f.counts[i]).collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    tracing::info!(
        frames = frames.len(),
        median_drawn = median(0),
        median_dropped = median(1),
        "marker: F4 pressed (something vanished?): the last {SECONDS} s of frames follow, oldest first; ago_ms, frame ms, drawn, dropped, gray (after a texture), null, first binds, pipelines being made, textures waiting"
    );
    tracing::info!(
        "marker: integer and data null views since the start, by format and the line that gave them: {}; integer ones made null as their new texture waited, by what the slot showed until then: {}",
        crate::descriptor::host::null_formats_text(),
        crate::descriptor::host::null_old_text()
    );
    for f in &frames {
        let [drawn, dropped, gray, after, null, binds] = f.counts;
        tracing::info!(
            "marker: {:>6.0} ago {:>6.1} ms  drawn {drawn:>6} dropped {dropped:>5} gray {gray:>4} ({after:>3}) null {null:>3} binds {binds:>3} making {:>3} waiting {:>4}",
            now_ms - f.at_ms,
            f.ms,
            f.making,
            f.waiting
        );
    }
}
